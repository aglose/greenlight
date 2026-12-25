const header = document.querySelector("header");
const menu = header.querySelector(".menu");
const nav = header.querySelector("nav");
const sections = Array.from(nav.querySelectorAll('a[href^="#"]'), link => ({
  link, section: document.querySelector(link.hash),
}));

function setMenu(open) {
  if (menu.getAttribute("aria-expanded") === String(open)) return;
  menu.setAttribute("aria-expanded", open);
  menu.textContent = open ? "Close" : "Menu";
}

menu.hidden = false;
menu.onclick = () => setMenu(menu.getAttribute("aria-expanded") !== "true");
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && menu.getAttribute("aria-expanded") === "true") {
    setMenu(false);
    menu.focus();
  }
});
document.addEventListener("click", event => {
  if (!menu.contains(event.target)) setMenu(false);
});
document.addEventListener("focusin", event => {
  if (event.target !== menu && !nav.contains(event.target)) setMenu(false);
});
matchMedia("(max-width: 960px)").addEventListener("change", () => setMenu(false));

// Keep native hash navigation and history. The final section can be too
// short to reach the header, especially on a tall screen.
let current;
function updateNavigation() {
  const height = header.offsetHeight;
  const threshold = height + innerHeight * 0.15;
  const atEnd = scrollY + innerHeight >= document.documentElement.scrollHeight - 1;
  let active;
  for (const { link, section } of sections) {
    const top = section.getBoundingClientRect().top;
    if (!atEnd && top > threshold) break;
    active = link;
    if (atEnd && link.hash === location.hash && top >= height - 1) break;
  }
  header.classList.toggle("scrolled", scrollY > 8);
  if (current === active) return;
  current?.removeAttribute("aria-current");
  active?.setAttribute("aria-current", "location");
  current = active;
}

window.addEventListener("scroll", updateNavigation, { passive: true });
window.addEventListener("resize", updateNavigation);
window.addEventListener("pageshow", updateNavigation);
window.addEventListener("hashchange", updateNavigation);
updateNavigation();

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
