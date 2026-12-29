import { renderIcon } from "../icons.js";

const navItems = [
  { id: "dashboard", label: "داشبورد", icon: "dashboard" },
  { id: "playground", label: "پلی‌گراند", icon: "playground" },
  { id: "library", label: "لایبری", icon: "library" },
  { id: "models", label: "مدل‌ها", icon: "models" },
  { id: "settings", label: "تنظیمات", icon: "settings" },
  { id: "stats", label: "اطلاعات", icon: "stats" },
];

export function renderSidebar(container, { activeView, theme, onNavigate, onToggleTheme }) {
  const navMarkup = navItems
    .map(
      (item) => `
      <button class="nav-item ${item.id === activeView ? "active" : ""}" data-view="${item.id}" type="button">
        ${renderIcon(item.icon)}
        <span>${item.label}</span>
      </button>
    `
    )
    .join("");

  container.innerHTML = `
    <nav class="nav-list">${navMarkup}</nav>
    <div class="sidebar-footer">
      <button class="theme-toggle" id="themeToggle" type="button">
        <span id="themeLabel">${theme === "dark" ? "تم روشن" : "تم تاریک"}</span>
        ${renderIcon("theme")}
      </button>
      <div class="tray-note">
        <span class="brand-dot tray-online"></span>
        <span>فعال در System Tray</span>
      </div>
    </div>
  `;

  const buttons = container.querySelectorAll(".nav-item");
  buttons.forEach((button) => {
    button.addEventListener("click", () => {
      const target = button.dataset.view;
      buttons.forEach((btn) => btn.classList.remove("active"));
      button.classList.add("active");
      onNavigate(target);
    });
  });

  container.querySelector("#themeToggle").addEventListener("click", onToggleTheme);
}

export function updateSidebarThemeLabel(theme) {
  const label = document.getElementById("themeLabel");
  if (label) {
    label.textContent = theme === "dark" ? "تم روشن" : "تم تاریک";
  }
}
