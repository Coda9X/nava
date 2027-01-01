export function installCustomTooltips(options = {}) {
  const onVisibilityChange =
    typeof options.onVisibilityChange === "function" ? options.onVisibilityChange : null;
  if (document.getElementById("navaTooltip")) {
    return;
  }
  const tip = document.createElement("div");
  tip.id = "navaTooltip";
  tip.className = "nava-tooltip";
  document.body.appendChild(tip);

  let activeTarget = null;

  const hide = () => {
    const wasVisible = tip.classList.contains("show");
    tip.classList.remove("show");
    activeTarget = null;
    if (wasVisible && onVisibilityChange) {
      onVisibilityChange(false);
    }
  };

  const show = (target) => {
    const text = target.getAttribute("data-tooltip") || target.getAttribute("title");
    if (!text) {
      return;
    }
    if (target.hasAttribute("title")) {
      target.setAttribute("data-tooltip", text);
      target.removeAttribute("title");
    }
    activeTarget = target;
    tip.textContent = text;
    tip.classList.add("show");
    const rect = target.getBoundingClientRect();
    const tipRect = tip.getBoundingClientRect();
    let top = rect.top - tipRect.height - 8;
    if (top < 8) {
      top = rect.bottom + 8;
    }
    let left = rect.left + (rect.width - tipRect.width) / 2;
    left = Math.max(8, Math.min(window.innerWidth - tipRect.width - 8, left));
    tip.style.top = `${top}px`;
    tip.style.left = `${left}px`;
    if (onVisibilityChange) {
      onVisibilityChange(true);
    }
  };

  document.addEventListener("mouseover", (event) => {
    const target = event.target.closest("[data-tooltip], [title]");
    if (target) {
      show(target);
    }
  });

  document.addEventListener("mouseout", (event) => {
    if (activeTarget && !activeTarget.contains(event.relatedTarget)) {
      hide();
    }
  });

  document.addEventListener("mousedown", hide);
  document.addEventListener("scroll", hide, true);
}
