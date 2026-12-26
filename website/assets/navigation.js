// The home template has no Material content container. Let the browser load
// that page in full while keeping instant navigation between reference pages.
document.addEventListener("click", event => {
  const link = event.target.closest("a[href]");
  const home = document.querySelector(".md-header .md-logo");
  if (link && home && !link.target && link.origin === home.origin && link.pathname === home.pathname) {
    link.target = "_self";
  }
}, true);
