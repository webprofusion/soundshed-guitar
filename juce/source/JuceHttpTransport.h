#pragma once

#include "net/Http.h"

#include <juce_core/juce_core.h>

#if !JUCE_WINDOWS
/// A native UI's HTTP through JUCE's URL, which the WebView build already relies on. Windows keeps
/// WinHTTP; macOS and Linux would otherwise have none here (core/src/net, whose
/// NSURLSession transport needs Objective-C++ enabled and whose libcurl one is opt-in).
class JuceHttpTransport final : public guitarfx::net::HttpTransport
{
  public:
    guitarfx::net::HttpResponse Perform(const guitarfx::net::HttpRequest& request,
                                        guitarfx::net::CancelToken& cancel) override
    {
        guitarfx::net::HttpResponse response;
        const bool sendsBody = request.method != "GET";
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

        juce::WebInputStream stream(url, sendsBody);
        stream.withExtraHeaders(headers)
            .withConnectionTimeout(request.timeoutMs)
            .withCustomRequestCommand(juce::String(request.method))
            .withNumRedirectsToFollow(5);

        if (!cancel.SetAbort([&stream] { stream.cancel(); }))
        {
            response.cancelled = true;
            return response;
        }

        const bool connected = stream.connect(nullptr);

        if (connected)
        {
            juce::MemoryOutputStream body;
            body.writeFromInputStream(stream, -1);
            response.body.assign(static_cast<const char*>(body.getData()), body.getDataSize());
            response.status = stream.getStatusCode();

            const auto& answer = stream.getResponseHeaders();

            for (int i = 0; i < answer.size(); ++i)
            {
                response.headers[answer.getAllKeys()[i].toLowerCase().toStdString()] =
                    answer.getAllValues()[i].toStdString();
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
