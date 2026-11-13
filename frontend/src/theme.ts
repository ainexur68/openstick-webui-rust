export type ThemeChoice = "system" | "light" | "dark";

const storageKey = "openstick-theme";
const themeColors = { dark: "#0b0b0c", light: "#f7f7f8" };
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

export function storedTheme(): ThemeChoice {
  try {
    const value = localStorage.getItem(storageKey);
    if (value === "light" || value === "dark") return value;
  } catch {}
  return "system";
}

export function applyTheme(choice: ThemeChoice) {
  const resolved =
    choice === "system" ? (darkQuery.matches ? "dark" : "light") : choice;
  document.documentElement.setAttribute("data-theme", resolved);
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", themeColors[resolved]);
}

export function saveTheme(choice: ThemeChoice) {
  try {
    if (choice === "system") localStorage.removeItem(storageKey);
    else localStorage.setItem(storageKey, choice);
  } catch {}
  applyTheme(choice);
}

applyTheme(storedTheme());
darkQuery.addEventListener("change", () => {
  if (storedTheme() === "system") applyTheme("system");
});
