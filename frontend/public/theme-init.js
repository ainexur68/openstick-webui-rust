(function () {
  var choice = "system";
  try {
    var stored = localStorage.getItem("openstick-theme");
    if (stored === "light" || stored === "dark") choice = stored;
  } catch (e) {}
  var dark =
    choice === "dark" ||
    (choice === "system" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
})();
