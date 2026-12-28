use rust_native_phone::{NativeView, android, host, ios};

ios! {
    use rust_native_phone::ios::{
        native_view,
        objc2::rc::Retained,
        objc2_ui_kit::UICalendarView,
    };

    /// The month calendar that comes with UIKit.
    pub fn calendar() -> NativeView {
        native_view(|mtm| Retained::into_super(UICalendarView::new(mtm)))
    }
}

android! {
    use jni::{JValue, jni_sig, jni_str};
    use rust_native_phone::android::native_view;

    /// The month calendar that comes with Android.
    pub fn calendar() -> NativeView {
        native_view(|env, context| {
            env.new_object(
                jni_str!("android/widget/CalendarView"),
                jni_sig!("(Landroid/content/Context;)V"),
                &[JValue::Object(context)],
            )
        })
    }
}

host! {
    /// Tests run on a computer, which has neither calendar.
    pub fn calendar() -> NativeView {
        NativeView::placeholder()
    }
}
