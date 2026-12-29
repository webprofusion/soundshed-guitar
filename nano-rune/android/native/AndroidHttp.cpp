// guitarfx::net::HttpTransport over Java's HttpURLConnection (com.soundshed.rune.HttpCall). One
// HttpCall object per request: it blocks the worker thread that runs it, hands the answer's body
// over in pieces, and can be cut short from another thread.

#include "AndroidHost.h"
#include "JniHelpers.h"

#include "net/Http.h"

#include <algorithm>
#include <cctype>
#include <memory>
#include <string>

namespace soundshed::rune_bridge::android
{
namespace
{
using guitarfx::net::CancelToken;
using guitarfx::net::HttpRequest;
using guitarfx::net::HttpResponse;

jclass gCallClass = nullptr;
jmethodID gConstructor = nullptr;
jmethodID gPerform = nullptr;
jmethodID gCancel = nullptr;
jfieldID gStatus = nullptr;
jfieldID gHeaders = nullptr;
jfieldID gError = nullptr;

/// A Java object kept alive from native code, released on whichever thread lets go last.
class GlobalRef
{
public:
    GlobalRef(JNIEnv* env, jobject object) : mObject(env->NewGlobalRef(object)) {}
    ~GlobalRef()
    {
        if (JNIEnv* env = Env(); env != nullptr && mObject != nullptr)
        {
            env->DeleteGlobalRef(mObject);
        }
    }
    GlobalRef(const GlobalRef&) = delete;
    GlobalRef& operator=(const GlobalRef&) = delete;

    jobject Get() const
    {
        return mObject;
    }

private:
    jobject mObject;
};

/// Where HttpCall.onBody puts the answer's body.
struct Sink
{
    const HttpRequest& request;
    HttpResponse& response;
};

/// "Name: value" lines, as HttpCall sends and takes headers. Neither side of one may hold a line
/// break, which would start another header.
bool IsOneLine(const std::string& text)
{
    return text.find_first_of("\r\n") == std::string::npos;
}

void ReadHeaders(const std::string& lines, HttpResponse& response)
{
    for (size_t start = 0; start < lines.size();)
    {
        const size_t end = std::min(lines.find('\n', start), lines.size());
        const size_t colon = lines.find(": ", start);

        if (colon != std::string::npos && colon < end)
        {
            std::string name = lines.substr(start, colon - start);
            std::transform(name.begin(), name.end(), name.begin(),
                           [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
            response.headers[name] = lines.substr(colon + 2, end - colon - 2);
        }

        start = end + 1;
    }
}

class JavaTransport final : public guitarfx::net::HttpTransport
{
public:
    HttpResponse Perform(const HttpRequest& request, CancelToken& cancel) override
    {
        HttpResponse response;
        JNIEnv* env = Env();

        if (env == nullptr)
        {
            response.error = "No Java environment";
            return response;
        }

        // Only this frame's local references: a worker thread never returns to Java to drop them.
        if (env->PushLocalFrame(16) != JNI_OK)
        {
            ClearException(env);
            response.error = "Out of memory";
            return response;
        }

        PerformInFrame(env, request, cancel, response);
        env->PopLocalFrame(nullptr);
        return response;
    }

private:
    static void PerformInFrame(JNIEnv* env, const HttpRequest& request, CancelToken& cancel, HttpResponse& response)
    {
        std::string headers;

        for (const auto& [name, value] : request.headers)
        {
            if (IsOneLine(name) && IsOneLine(value))
            {
                headers += name + ": " + value + "\n";
            }
        }

        jobject local = env->NewObject(gCallClass, gConstructor);

        if (local == nullptr)
        {
            ClearException(env);
            response.error = "Out of memory";
            return;
        }

        // Shared with the abort, which may still be running after this request has ended.
        const auto call = std::make_shared<GlobalRef>(env, local);
        const bool armed = cancel.SetAbort([call] {
            if (JNIEnv* abortEnv = Env(); abortEnv != nullptr)
            {
                abortEnv->CallVoidMethod(call->Get(), gCancel);
                ClearException(abortEnv);
            }
        });

        if (!armed)
        {
            response.cancelled = true;
            return;
        }

        Sink sink{request, response};
        env->CallVoidMethod(local, gPerform, ToBytes(env, request.method), ToBytes(env, request.url),
                            ToBytes(env, headers), request.method == "GET" ? nullptr : ToBytes(env, request.body),
                            static_cast<jint>(request.timeoutMs),
                            static_cast<jlong>(reinterpret_cast<intptr_t>(&sink)));
        const bool threw = ClearException(env);
        cancel.ClearAbort();

        response.cancelled = cancel.IsCancelled();
        response.error = FromBytes(env, static_cast<jbyteArray>(env->GetObjectField(local, gError)));

        if (threw && response.error.empty())
        {
            response.error = "The request failed";
        }

        if (!response.error.empty() || response.cancelled)
        {
            // Cut off part way: no answer, whatever its first line said.
            response.status = 0;
            response.body.clear();
            return;
        }

        response.status = env->GetIntField(local, gStatus);
        ReadHeaders(FromBytes(env, static_cast<jbyteArray>(env->GetObjectField(local, gHeaders))), response);
    }
};
} // namespace

bool BindHttp(JNIEnv* env)
{
    jclass local = env->FindClass("com/soundshed/rune/HttpCall");

    if (local == nullptr)
    {
        return false;
    }

    gCallClass = static_cast<jclass>(env->NewGlobalRef(local));
    env->DeleteLocalRef(local);
    gConstructor = env->GetMethodID(gCallClass, "<init>", "()V");
    gPerform = env->GetMethodID(gCallClass, "perform", "([B[B[B[BIJ)V");
    gCancel = env->GetMethodID(gCallClass, "cancel", "()V");
    gStatus = env->GetFieldID(gCallClass, "status", "I");
    gHeaders = env->GetFieldID(gCallClass, "headers", "[B");
    gError = env->GetFieldID(gCallClass, "error", "[B");
    return gConstructor != nullptr && gPerform != nullptr && gCancel != nullptr && gStatus != nullptr &&
           gHeaders != nullptr && gError != nullptr;
}

std::shared_ptr<guitarfx::net::HttpTransport> MakeHttpTransport()
{
    return std::make_shared<JavaTransport>();
}
} // namespace soundshed::rune_bridge::android

/// A piece of the answer's body, on the thread that called perform. False stops the transfer.
extern "C" JNIEXPORT jboolean JNICALL Java_com_soundshed_rune_HttpCall_onBody(JNIEnv* env, jclass, jlong sinkHandle,
                                                                             jbyteArray data, jint size, jlong total)
{
    auto& sink = *reinterpret_cast<soundshed::rune_bridge::android::Sink*>(static_cast<intptr_t>(sinkHandle));
    std::string piece(static_cast<size_t>(size), '\0');
    env->GetByteArrayRegion(data, 0, size, reinterpret_cast<jbyte*>(piece.data()));

    if (sink.request.onChunk)
    {
        return sink.request.onChunk(piece.data(), piece.size(), static_cast<std::uint64_t>(std::max<jlong>(total, 0)))
                   ? JNI_TRUE
                   : JNI_FALSE;
    }

    sink.response.body += piece;
    return JNI_TRUE;
}
