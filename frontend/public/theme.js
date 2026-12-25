// Runs before the first paint so the saved theme never flashes.
// A separate file because the content security policy forbids inline scripts.
try {
  if (localStorage.getItem("theme") === "light") {
    document.documentElement.dataset.theme = "light";
  }
} catch {
  // Storage can be blocked; the dark default still applies.
}
