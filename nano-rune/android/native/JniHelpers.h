#pragma once

// JNI helpers shared by AndroidHost.cpp and AndroidHttp.cpp.

#include <jni.h>

#include <string>
#include <string_view>

namespace soundshed::rune_bridge::android
{
/// This thread's JNI environment. A thread the engine made is attached on first use, and detached
/// when it ends.
JNIEnv* Env();

/// Text crosses as UTF-8 bytes: JNI's own string functions take "modified UTF-8", which is not the
/// same for characters outside the BMP.
jbyteArray ToBytes(JNIEnv* env, std::string_view text);
std::string FromBytes(JNIEnv* env, jbyteArray bytes);

/// True if a Java exception was pending; it is logged and cleared.
bool ClearException(JNIEnv* env);

/// Looks up HttpCall's class and methods. Called from JNI_OnLoad, the one place where native code
/// can find the app's classes by name.
bool BindHttp(JNIEnv* env);
} // namespace soundshed::rune_bridge::android
