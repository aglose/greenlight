const menu = document.querySelector(".menu");
menu.hidden = false;
menu.onclick = () => menu.setAttribute("aria-expanded", menu.ariaExpanded !== "true");
document.querySelector("nav").onclick = () => menu.setAttribute("aria-expanded", "false");
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && menu.ariaExpanded === "true") {
    menu.setAttribute("aria-expanded", "false");
    menu.focus();
  }
});

const example = document.querySelector(".example");
const preview = example.querySelector("button");
const expression = example.querySelector("mark");
const original = expression.textContent;
preview.hidden = false;
preview.onclick = () => {
  const fixed = example.classList.toggle("fixed");
  expression.textContent = fixed ? "any { it >= 500 }" : original;
  preview.textContent = fixed ? "Show original" : "Preview fix";
  preview.setAttribute("aria-pressed", fixed);
};

const method = document.querySelector("select");
const installer = document.querySelector(".command code");
const commands = [
  installer.textContent,
  "brew tap aglose/tap && brew trust aglose/tap && brew install --cask greenlight",
  "irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex",
  "cargo install --git https://github.com/aglose/greenlight",
];
const feedback = document.querySelector("[role=status]");
method.disabled = false;
method.onchange = () => {
  installer.textContent = commands[method.selectedIndex];
  feedback.textContent = "";
};
method.onchange();

for (const button of document.querySelectorAll(".command button")) {
  button.hidden = false;
  button.onclick = async () => {
    const code = button.previousElementSibling;
    try {
      await navigator.clipboard.writeText(code.textContent);
      feedback.textContent = code === installer ? "Install command copied." : "Project commands copied.";
    } catch {
      window.getSelection().selectAllChildren(code);
      feedback.textContent = "Text selected. Use your device’s Copy command.";
    }
  };
}
