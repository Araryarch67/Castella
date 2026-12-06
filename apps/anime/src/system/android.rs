//! Android platform calls over JNI: system-bar insets and handing a video to the device's player.

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};

/// Run `f` with the JNI env and the app's Activity (the context `ndk-context` holds).
fn with_activity<T>(f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let ctx = ndk_context::android_context();
    if ctx.vm().is_null() || ctx.context().is_null() {
        return None;
    }
    // SAFETY: both pointers come from ndk-context, set up by android-activity before `android_main`.
    let vm = unsafe { JavaVM::from_raw(ctx.vm() as _) };
    vm.attach_current_thread(|env| -> jni::errors::Result<T> {
        let raw: jni::sys::jobject = ctx.context() as _;
        // SAFETY: ndk-context promises a global reference to an android.content.Context.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw) }?;
        f(env, &activity)
    })
    .ok()
}

/// System bar insets in physical pixels (left, top, right, bottom). Only from Android 15, which
/// forces edge-to-edge; older versions lay the window out below the bars already.
pub fn insets() -> Option<[f32; 4]> {
    with_activity(|env, activity| {
        let sdk = env.get_static_field(jni_str!("android/os/Build$VERSION"), jni_str!("SDK_INT"), jni_sig!("I"))?.i()?;
        if sdk < 35 {
            return Ok(None);
        }
        let window = env.call_method(activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let insets = env.call_method(&decor, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let mut side = |name| env.call_method(&insets, name, jni_sig!("()I"), &[]).and_then(|v| v.i()).map(|v| v as f32);
        Ok(Some([
            side(jni_str!("getSystemWindowInsetLeft"))?,
            side(jni_str!("getSystemWindowInsetTop"))?,
            side(jni_str!("getSystemWindowInsetRight"))?,
            side(jni_str!("getSystemWindowInsetBottom"))?,
        ]))
    })
    .flatten()
}

/// Open `url` in the device's video player (VLC, MX Player, the browser...). False when nothing
/// can play it.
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
