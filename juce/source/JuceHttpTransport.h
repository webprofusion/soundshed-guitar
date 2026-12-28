#pragma once

#include "net/Http.h"

#include <juce_core/juce_core.h>

#include <memory>

#if !JUCE_WINDOWS
/// HTTP through JUCE's URL, for what has no transport of its own in core/src/net: Android, and BSD.
/// Not for Linux, where JUCE without curl speaks only plain http.
class JuceHttpTransport final : public guitarfx::net::HttpTransport
{
  public:
    guitarfx::net::HttpResponse Perform(const guitarfx::net::HttpRequest& request,
                                        guitarfx::net::CancelToken& cancel) override
    {
        guitarfx::net::HttpResponse response;
        const std::string method = request.method.empty() ? "GET" : request.method;
        const bool sendsBody = method != "GET" && method != "HEAD" &&
                               (!request.body.empty() || method == "POST" || method == "PUT" || method == "PATCH");
        juce::URL url(juce::String::fromUTF8(request.url.c_str()));

        if (sendsBody)
        {
            url = url.withPOSTData(juce::MemoryBlock(request.body.data(), request.body.size()));
        }

        juce::String headers;

        for (const auto& [name, value] : request.headers)
        {
            headers << juce::String::fromUTF8(name.c_str()) << ": " << juce::String::fromUTF8(value.c_str()) << "\r\n";
        }

        // Shared with the abort: CancelToken may call one it copied just after the request finished.
        const auto shared = std::make_shared<juce::WebInputStream>(url, sendsBody);
        auto& stream = *shared;
        stream.withExtraHeaders(headers)
            .withConnectionTimeout(request.timeoutMs)
            .withCustomRequestCommand(juce::String(method))
            .withNumRedirectsToFollow(5);

        if (!cancel.SetAbort([shared] { shared->cancel(); }))
        {
            response.cancelled = true;
            return response;
        }

        const bool connected = stream.connect(nullptr);

        if (connected)
        {
            response.status = stream.getStatusCode();

            const auto& answer = stream.getResponseHeaders();

            for (int i = 0; i < answer.size(); ++i)
            {
                response.headers[answer.getAllKeys()[i].toLowerCase().toStdString()] =
                    answer.getAllValues()[i].toStdString();
            }

            if (request.onChunk)
            {
                const auto totalLen = stream.getTotalLength();
                const auto totalBytes = totalLen > 0 ? static_cast<std::uint64_t>(totalLen) : std::uint64_t{0};
                char buf[16384];

                while (!stream.isExhausted() && !cancel.IsCancelled())
                {
                    const int n = stream.read(buf, static_cast<int>(sizeof(buf)));

                    if (n <= 0)
                    {
                        break;
                    }

                    if (!request.onChunk(buf, static_cast<std::size_t>(n), totalBytes))
                    {
                        cancel.Cancel();
                        break;
                    }
                }
            }
            else
            {
                juce::MemoryOutputStream body;
                body.writeFromInputStream(stream, -1);
                response.body.assign(static_cast<const char*>(body.getData()), body.getDataSize());
            }
        }

        cancel.ClearAbort();
        response.cancelled = cancel.IsCancelled();

        if (response.status == 0)
        {
            response.error = response.cancelled ? "Cancelled" : (connected ? "No answer" : "Could not connect");
        }

        return response;
    }
};
#endif
