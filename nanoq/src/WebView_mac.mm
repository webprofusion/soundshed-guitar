// WebView on macOS: a WKWebView as a subview of Elements' view (WebView.h). Compiled with ARC.
//
// Elements' view is flipped (top-left origin) and lays out in points, so Place's numbers are the
// subview's frame as they come and PixelScale is 1. WebKit keeps its cookies (YouTube's consent)
// in the host app's default data store: `dataFolder` has no say here.

#include "WebView.h"

#include "Log.h"

#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

#include <algorithm>
#include <memory>
#include <string>

namespace nanoq
{
class WebKitMacView;
}

/// The navigation and UI delegate. It holds the C++ side by a plain pointer the view clears
/// before it goes, since WebKit may call a delegate after the view has started to close.
@interface NanoQWebViewDelegate : NSObject <WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler>
@property(nonatomic, assign) nanoq::WebKitMacView* owner;
@end

namespace nanoq
{
namespace
{
std::string Utf8(NSURL* url)
{
    const char* text = url != nil ? url.absoluteString.UTF8String : nullptr;
    return text != nullptr ? text : "";
}

bool IsWeb(const std::string& url)
{
    return url.rfind("https://", 0) == 0 || url.rfind("http://", 0) == 0;
}
} // namespace

class WebKitMacView final : public WebView
{
  public:
    WebKitMacView(NSView* parent, Options options) : mOptions(std::move(options))
    {
        WKWebViewConfiguration* config = [[WKWebViewConfiguration alloc] init];
        // The player starts on a click in Nano Q, which the page never sees as a gesture of its own.
        config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeNone;

        mDelegate = [[NanoQWebViewDelegate alloc] init];
        mDelegate.owner = this;
        if (mOptions.onMessage)
        {
            [config.userContentController addScriptMessageHandler:mDelegate name:@"nanoq"];
        }

        mWeb = [[WKWebView alloc] initWithFrame:NSZeroRect configuration:config];
        mWeb.navigationDelegate = mDelegate;
        mWeb.UIDelegate = mDelegate;
        mWeb.allowsMagnification = NO;
        mWeb.allowsBackForwardNavigationGestures = NO;
        // Dark behind the page while it loads, as the cards around it.
        mWeb.wantsLayer = YES;
        mWeb.layer.backgroundColor = NSColor.blackColor.CGColor;
        if (@available(macOS 12.0, *))
        {
            mWeb.underPageBackgroundColor = NSColor.blackColor;
        }
        mWeb.hidden = YES;
        [parent addSubview:mWeb];
    }

    ~WebKitMacView() override
    {
        mDelegate.owner = nullptr;
        [mWeb.configuration.userContentController removeScriptMessageHandlerForName:@"nanoq"];
        [mWeb stopLoading];
        mWeb.navigationDelegate = nil;
        mWeb.UIDelegate = nil;
        // Gone, so the page (and any sound it makes) goes with it.
        [mWeb removeFromSuperview];
        mWeb = nil;
    }

    void Navigate(const std::string& url) override
    {
        if (url == mUrl)
        {
            return;
        }

        mUrl = url;
        NSURL* target = [NSURL URLWithString:[NSString stringWithUTF8String:url.c_str()]];

        if (target == nil)
        {
            Log("WebView: not a URL: " + url);
            return;
        }

        [mWeb loadRequest:[NSURLRequest requestWithURL:target]];
    }

    void LoadHtml(const std::string& html, const std::filesystem::path& localAssetDir = {}) override
    {
        mUrl.clear();
        NSString* htmlStr = [NSString stringWithUTF8String:html.c_str()];
        NSURL* baseUrl = nil;
        if (!localAssetDir.empty())
        {
            const std::string dirStr = localAssetDir.string();
            baseUrl = [NSURL fileURLWithPath:[NSString stringWithUTF8String:dirStr.c_str()] isDirectory:YES];
        }
        [mWeb loadHTMLString:htmlStr baseURL:baseUrl];
    }

    bool EvalJs(const std::string& script) override
    {
        if (script.empty())
        {
            return false;
        }
        NSString* js = [NSString stringWithUTF8String:script.c_str()];
        [mWeb evaluateJavaScript:js completionHandler:nil];
        return true;
    }

    void Place(int x, int y, int width, int height) override
    {
        const NSRect frame = NSMakeRect(x, y, std::max(0, width), std::max(0, height));

        if (!NSEqualRects(frame, mWeb.frame))
        {
            mWeb.frame = frame;
        }
    }

    void Show(bool visible) override
    {
        if (mWeb.hidden == visible)
        {
            mWeb.hidden = !visible;
        }
    }

    bool PlayingAudio() const override
    {
        // Asked each time and answered a moment later: what the last answer said.
        if (@available(macOS 12.0, *))
        {
            auto playing = mPlaying;
            [mWeb requestMediaPlaybackStateWithCompletionHandler:^(WKMediaPlaybackState state) {
              *playing = state == WKMediaPlaybackStatePlaying;
            }];
            return *mPlaying;
        }

        return false;
    }

    bool Failed() const override
    {
        // A WKWebView always exists; a page that fails to load says so in the log instead.
        return false;
    }

    /// Whether the main frame may go to `url`; anything else goes to the browser.
    bool Allow(const std::string& url)
    {
        if (!mOptions.allowNavigation || mOptions.allowNavigation(url))
        {
            return true;
        }

        OpenExternal(url);
        return false;
    }

    void OpenExternal(const std::string& url)
    {
        if (mOptions.openExternal && IsWeb(url))
        {
            mOptions.openExternal(url);
        }
    }

    void OnMessage(const std::string& msg)
    {
        if (mOptions.onMessage)
        {
            mOptions.onMessage(msg);
        }
    }

    void LoadFailed(NSError* error)
    {
        // A navigation this view cancelled itself (Allow said no) is not a failure.
        if ([error.domain isEqualToString:NSURLErrorDomain] && error.code == NSURLErrorCancelled)
        {
            return;
        }

        const char* why = error.localizedDescription.UTF8String;
        Log("WebView could not load " + mUrl + ": " + (why != nullptr ? why : "unknown error"));
    }

  private:
    Options mOptions;
    WKWebView* mWeb = nil;
    NanoQWebViewDelegate* mDelegate = nil;
    std::string mUrl;
    // Shared with the playback-state callback, which may answer after this view is gone.
    std::shared_ptr<bool> mPlaying = std::make_shared<bool>(false);
};

bool WebView::IsSupported() noexcept
{
    return true;
}

std::unique_ptr<WebView> WebView::Create(void* parentWindow, Options options)
{
    if (parentWindow == nullptr)
    {
        return nullptr;
    }

    return std::make_unique<WebKitMacView>((__bridge NSView*)parentWindow, std::move(options));
}

float WebView::PixelScale(void*)
{
    return 1.0f;
}
} // namespace nanoq

@implementation NanoQWebViewDelegate

- (void)webView:(WKWebView*)webView
    decidePolicyForNavigationAction:(WKNavigationAction*)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler
{
    // Frames inside the page (YouTube's player in the wrapper's iframe) load as they like; the
    // page itself stays within what is allowed. No target frame: a new window, handled below.
    if (self.owner == nullptr || action.targetFrame == nil || !action.targetFrame.isMainFrame)
    {
        decisionHandler(WKNavigationActionPolicyAllow);
        return;
    }

    const auto url = nanoq::Utf8(action.request.URL);
    decisionHandler(self.owner->Allow(url) ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}

- (WKWebView*)webView:(WKWebView*)webView
    createWebViewWithConfiguration:(WKWebViewConfiguration*)configuration
               forNavigationAction:(WKNavigationAction*)action
                    windowFeatures:(WKWindowFeatures*)windowFeatures
{
    // Every new window (YouTube's logo, "Watch on YouTube") goes to the browser.
    if (self.owner != nullptr)
    {
        self.owner->OpenExternal(nanoq::Utf8(action.request.URL));
    }

    return nil;
}

- (void)webView:(WKWebView*)webView
    didFailProvisionalNavigation:(WKNavigation*)navigation
                       withError:(NSError*)error
{
    if (self.owner != nullptr)
    {
        self.owner->LoadFailed(error);
    }
}

- (void)webView:(WKWebView*)webView didFailNavigation:(WKNavigation*)navigation withError:(NSError*)error
{
    if (self.owner != nullptr)
    {
        self.owner->LoadFailed(error);
    }
}

- (void)userContentController:(WKUserContentController*)userContentController
      didReceiveScriptMessage:(WKScriptMessage*)message
{
    if (self.owner != nullptr && [message.body isKindOfClass:[NSString class]])
    {
        const char* utf8 = [(NSString*)message.body UTF8String];
        if (utf8 != nullptr)
        {
            self.owner->OnMessage(utf8);
        }
    }
}

@end
