//! Android platform calls over JNI: system-bar insets, handing a video to the device's player
//! and attaching threads that need the JVM.

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};

use std::sync::atomic::{AtomicPtr, Ordering};

/// The Activity (a global reference android-activity keeps alive), from `AndroidApp`. ndk-context
/// holds the Application instead, which has no window and cannot start activities on its own.
static ACTIVITY: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

pub fn set_activity(activity: *mut std::ffi::c_void) {
    ACTIVITY.store(activity, Ordering::SeqCst);
}

/// Run `f` on this thread attached to the JVM; some NDK calls (MediaExtractor on an HTTP URL)
/// refuse to work otherwise.
pub fn attached<T>(f: impl FnOnce() -> T) -> Option<T> {
    let ctx = ndk_context::android_context();
    if ctx.vm().is_null() {
        return None;
    }
    // SAFETY: the VM pointer comes from ndk-context, set up by android-activity before `android_main`.
    let vm = unsafe { JavaVM::from_raw(ctx.vm() as _) };
    vm.attach_current_thread(|_| Ok::<_, jni::errors::Error>(f())).ok()
}

/// Run `f` with the JNI env and the app's Activity.
fn with_activity<T>(f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let ctx = ndk_context::android_context();
    let activity = ACTIVITY.load(Ordering::SeqCst);
    if ctx.vm().is_null() || activity.is_null() {
        return None;
    }
    // SAFETY: the VM pointer comes from ndk-context, set up by android-activity before `android_main`.
    let vm = unsafe { JavaVM::from_raw(ctx.vm() as _) };
    let r = vm.attach_current_thread(|env| -> jni::errors::Result<T> {
        let raw: jni::sys::jobject = activity as _;
        // SAFETY: android-activity keeps this global reference to the Activity for the app's life.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw) }?;
        let r = f(env, &activity);
        // A Java exception left pending would make every later JNI call on this thread fail.
        if r.is_err() {
            let _ = env.exception_clear();
        }
        r
    });
    r.ok()
}

/// How far the system bars (and the keyboard) cover the window, in physical pixels (left, top,
/// right, bottom): the window's bounds minus its visible display frame. Measured rather than
/// assumed per Android version, since whether the app draws under the bars depends on the
/// version, the device and its theme.
pub fn insets() -> Option<[f32; 4]> {
    with_activity(|env, activity| {
        let window = env.call_method(activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let (w, h) = (
            env.call_method(&decor, jni_str!("getWidth"), jni_sig!("()I"), &[])?.i()?,
            env.call_method(&decor, jni_str!("getHeight"), jni_sig!("()I"), &[])?.i()?,
        );
        if w == 0 || h == 0 {
            return Ok(None);
        }
        let loc = env.new_int_array(2)?;
        env.call_method(&decor, jni_str!("getLocationOnScreen"), jni_sig!("([I)V"), &[JValue::Object(&loc)])?;
        let mut xy = [0; 2];
        loc.get_region(env, 0, &mut xy)?;
        let frame = env.new_object(jni_str!("android/graphics/Rect"), jni_sig!("()V"), &[])?;
        env.call_method(&decor, jni_str!("getWindowVisibleDisplayFrame"), jni_sig!("(Landroid/graphics/Rect;)V"), &[JValue::Object(&frame)])?;
        let mut side = |name| env.get_field(&frame, name, jni_sig!("I")).and_then(|v| v.i());
        let [l, t, r, b] = [side(jni_str!("left"))?, side(jni_str!("top"))?, side(jni_str!("right"))?, side(jni_str!("bottom"))?];
        Ok(Some(overlap([xy[0], xy[1], xy[0] + w, xy[1] + h], [l, t, r, b])))
    })
    .flatten()
}

/// How far `visible` (left, top, right, bottom) falls inside `window` on each side.
fn overlap(window: [i32; 4], visible: [i32; 4]) -> [f32; 4] {
    [visible[0] - window[0], visible[1] - window[1], window[2] - visible[2], window[3] - visible[3]].map(|d| d.max(0) as f32)
}

/// Play `url` in the device's video player, with an optional subtitle file URL (read by VLC and
/// MX Player; other players ignore it).
pub fn open_video(url: &str, subtitle: Option<&str>) -> bool {
    with_activity(|env, activity| {
        let url = env.new_string(url)?;
        let uri = env.call_static_method(jni_str!("android/net/Uri"), jni_str!("parse"), jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"), &[JValue::Object(&url)])?.l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(jni_str!("android/content/Intent"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&action)])?;
        let mime = env.new_string("video/*")?;
        env.call_method(
            &intent,
            jni_str!("setDataAndType"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&uri), JValue::Object(&mime)],
        )?;
        if let Some(sub) = subtitle {
            let sub = env.new_string(sub)?;
            let put = jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;");
            let vlc = env.new_string("subtitles_location")?;
            env.call_method(&intent, jni_str!("putExtra"), put, &[JValue::Object(&vlc), JValue::Object(&sub)])?;
            let sub_uri = env.call_static_method(jni_str!("android/net/Uri"), jni_str!("parse"), jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"), &[JValue::Object(&sub)])?.l()?;
            let subs = env.new_object_array(1, jni_str!("android/os/Parcelable"), &sub_uri)?;
            let mx = env.new_string("subs")?;
            env.call_method(&intent, jni_str!("putExtra"), jni_sig!("(Ljava/lang/String;[Landroid/os/Parcelable;)Landroid/content/Intent;"), &[JValue::Object(&mx), JValue::Object(&subs)])?;
        }
        env.call_method(activity, jni_str!("startActivity"), jni_sig!("(Landroid/content/Intent;)V"), &[JValue::Object(&intent)])?;
        Ok(())
    })
    .is_some()
}
