use jni::{Env, JValue, errors::Result, jni_sig, jni_str, objects::JObject};
use rust_native_phone_core::{NativeView, NodeId};

type Make = dyn for<'a> Fn(&mut Env<'a>, &JObject<'a>, &JObject<'a>) -> Result<JObject<'a>>;
type Update = dyn for<'a> Fn(&mut Env<'a>, &JObject<'a>) -> Result<()>;

pub(crate) struct NativeFactory {
    make: Box<Make>,
    pub(crate) update: Box<Update>,
}

impl NativeFactory {
    pub(crate) fn make<'a>(
        &self,
        env: &mut Env<'a>,
        context: &JObject<'a>,
        id: NodeId,
    ) -> Result<JObject<'a>> {
        let events = env.new_object(
            jni_str!("dev/rustnative/phone/NativeEvents"),
            jni_sig!("(I)V"),
            &[JValue::Int(id.cast_signed())],
        )?;
        (self.make)(env, context, &events)
    }
}

/// Make an Android view once per activity, using the activity as its context.
pub fn native_view(
    make: impl for<'a> Fn(&mut Env<'a>, &JObject<'a>) -> Result<JObject<'a>> + 'static,
) -> NativeView {
    native_view_with_update(move |env, context, _| make(env, context), |_, _| Ok(()))
}

/// Make a view once per activity, then apply state on mount and each new description.
/// The last argument of `make` is a `NativeEvents` object. Set it as an `OnClickListener`
/// to emit `"click"`, or call `send(String)` on it from a custom listener.
pub fn native_view_with_update(
    make: impl for<'a> Fn(&mut Env<'a>, &JObject<'a>, &JObject<'a>) -> Result<JObject<'a>> + 'static,
    update: impl for<'a> Fn(&mut Env<'a>, &JObject<'a>) -> Result<()> + 'static,
) -> NativeView {
    NativeView::from_factory(NativeFactory {
        make: Box::new(make),
        update: Box::new(update),
    })
}
