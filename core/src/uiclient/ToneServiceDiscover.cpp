// ToneServiceDiscover.cpp - the requests the Tone 3000 tab's Discover view and tone pages make:
// this week's trending tones, the most downloaded creators, and searches with every option (a
// creator's tones, a row's page size). The rest of ToneService is in ToneService.cpp.

#include "uiclient/Strings.h"
#include "uiclient/ToneService.h"

namespace guitarfx::uiclient
{
namespace
{
/// The error the web UI's fetches throw for an answer that is not OK, or the transport's own.
std::string AnswerError(int status, const std::string& error)
{
    return status == 0 ? error : Tr("common.tone3000Answered", {{"status", status}});
}
} // namespace

void ToneService::SearchTone3000(const tone3000::SearchQuery& search, TonesCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::TonesSearchPath(search)),
                [callback = std::move(callback)](const HttpResult& result) {
                    if (result.status != 200)
                    {
                        callback({}, AnswerError(result.status, result.error));
                        return;
                    }

                    const auto body = nlohmann::json::parse(result.body, nullptr, false);

                    if (body.is_discarded())
                    {
                        callback({}, Tr("tones.tone3000SentAnAnswerThat"));
                        return;
                    }

                    callback(tone3000::ParseTones(body), {});
                });
}

void ToneService::Tone3000Trending(const std::string& gear, TonesCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::TrendingPath(gear)),
                [callback = std::move(callback)](const HttpResult& result) {
                    if (result.status != 200)
                    {
                        callback({}, AnswerError(result.status, result.error));
                        return;
                    }

                    const auto body = nlohmann::json::parse(result.body, nullptr, false);

                    if (body.is_discarded())
                    {
                        callback({}, Tr("tones.tone3000SentAnAnswerThat"));
                        return;
                    }

                    callback(tone3000::ParseTones(body), {});
                });
}

void ToneService::Tone3000Users(UsersCallback callback)
{
    Tone3000Get(tone3000::OfficialUrl(tone3000::UsersPath()),
                [callback = std::move(callback)](const HttpResult& result) {
                    if (result.status != 200)
                    {
                        callback({}, AnswerError(result.status, result.error));
                        return;
                    }

                    const auto body = nlohmann::json::parse(result.body, nullptr, false);

                    if (body.is_discarded())
                    {
                        callback({}, Tr("tones.tone3000SentAnAnswerThat"));
                        return;
                    }

                    callback(tone3000::ParseUsers(body).items, {});
                });
}
} // namespace guitarfx::uiclient
