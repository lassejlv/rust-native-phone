# Rust calls these through JNI, which the shrinker can't see.
-keep class dev.rustnative.phone.Host { *; }
-keep class dev.rustnative.phone.Native { *; }
