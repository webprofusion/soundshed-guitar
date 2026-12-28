#include "MacQuitReason.h"

#import <Foundation/Foundation.h>

namespace soundshed
{
bool macQuitIsFromSystem()
{
    // loginwindow's quit event says why ('why?', kAEQuitReason); one from the Dock, and Cmd+Q, do not.
    constexpr AEKeyword quitReason = 0x7768793F;
    NSAppleEventDescriptor* event = [[NSAppleEventManager sharedAppleEventManager] currentAppleEvent];
    return event != nil && [event attributeDescriptorForKeyword:quitReason] != nil;
}
} // namespace soundshed
