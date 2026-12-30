/**
 * Whether this is the Android or iOS app. An iPad's WebView calls itself a Mac, but no Mac has a
 * touch screen.
 */
export function isMobileApp(): boolean {
  if (typeof navigator === "undefined") return false;
  const agent = navigator.userAgent;
  return /Android|iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1);
}
