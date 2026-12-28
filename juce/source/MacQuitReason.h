#pragma once

namespace soundshed
{
/// Whether the quit being handled now comes from macOS logging out, restarting or shutting down,
/// rather than from the user quitting the app. Only true during that request.
bool macQuitIsFromSystem();
} // namespace soundshed
