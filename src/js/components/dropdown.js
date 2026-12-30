import { resolveFlagCode } from "../flags.js";

const CHEVRON_SVG = `<svg class="nava-select-chevron" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>`;

let openInstances = new Set();
let globalListenersInstalled = false;

function installGlobalListeners() {
  if (globalListenersInstalled) {
    return;
  }
  globalListenersInstalled = true;
  document.addEventListener("click", (event) => {
    for (const inst of openInstances) {
      if (!inst.root.contains(event.target)) {
        inst.close();
      }
    }
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      for (const inst of Array.from(openInstances)) {
        inst.close(true);
      }
    }
  });
}

function createFlagNode(flagSlug) {
  const code = resolveFlagCode(flagSlug);
  if (!code) {
    return null;
  }
  const span = document.createElement("span");
  span.className = `flag-icon nava-select-flag flag-${code}`;
  span.setAttribute("aria-hidden", "true");
  return span;
}

/**
 * Reusable theme-aware custom dropdown component (RTL-safe, flags, keyboard nav).
 *
 * Option shape:
 * - { value, label, flag?, disabled?, subtext?, tooltip?, groupLabel? }
 * - { type: "group", label } for non-selectable section header
 */
export function createCustomDropdown(mountEl, config = {}) {
  installGlobalListeners();

  const root = document.createElement("div");
  root.className = "nava-select";
  if (config.className) {
    root.classList.add(...config.className.split(/\s+/).filter(Boolean));
  }
  if (config.id) {
    root.id = config.id;
  }
  if (config.style) {
    root.setAttribute("style", config.style);
  } else if (mountEl && mountEl.getAttribute("style")) {
    root.setAttribute("style", mountEl.getAttribute("style"));
  }

  const trigger = document.createElement("button");
  trigger.type = "button";
  trigger.className = "nava-select-trigger";
  trigger.setAttribute("aria-haspopup", "listbox");
  trigger.setAttribute("aria-expanded", "false");

  const triggerContent = document.createElement("span");
  triggerContent.className = "nava-select-value";

  const chevronWrap = document.createElement("span");
  chevronWrap.className = "nava-select-chevron-wrap";
  chevronWrap.innerHTML = CHEVRON_SVG;

  trigger.appendChild(triggerContent);
  trigger.appendChild(chevronWrap);

  const menu = document.createElement("div");
  menu.className = "nava-select-menu";
  menu.setAttribute("role", "listbox");

  root.appendChild(trigger);
  root.appendChild(menu);

  if (mountEl && mountEl.parentNode) {
    mountEl.parentNode.replaceChild(root, mountEl);
  }

  let items = [];
  let selectedValue = config.value ?? "";
  let selectedLabelOverride = "";
  let isDisabled = Boolean(config.disabled);
  let isOpen = false;
  let highlightedIndex = -1;
  let placeholder = config.placeholder || "انتخاب کنید";
  const onChange = typeof config.onChange === "function" ? config.onChange : null;
  const onOpen = typeof config.onOpen === "function" ? config.onOpen : null;

  function selectableOptions() {
    return items.filter((item) => item && item.type !== "group" && !item.disabled);
  }

  function findOptionByValue(val) {
    return items.find((item) => item && item.type !== "group" && String(item.value) === String(val));
  }

  function renderTrigger() {
    trigger.disabled = isDisabled;
    root.classList.toggle("is-disabled", isDisabled);
    triggerContent.innerHTML = "";

    const active = findOptionByValue(selectedValue);
    const labelText = selectedLabelOverride || active?.label || placeholder;
    if (active?.flag) {
      const flag = createFlagNode(active.flag);
      if (flag) {
        triggerContent.appendChild(flag);
      }
    }
    const textSpan = document.createElement("span");
    textSpan.className = "nava-select-label";
    textSpan.textContent = labelText;
    triggerContent.appendChild(textSpan);

    const tooltip = active?.tooltip || labelText;
    if (tooltip) {
      trigger.setAttribute("data-tooltip", tooltip);
    } else {
      trigger.removeAttribute("data-tooltip");
    }
  }

  function renderMenu() {
    menu.innerHTML = "";
    const selectableNodes = [];

    if (items.length === 0) {
      const empty = document.createElement("div");
      empty.className = "nava-select-empty";
      empty.textContent = placeholder;
      menu.appendChild(empty);
      return;
    }

    items.forEach((item) => {
      if (!item) {
        return;
      }
      if (item.type === "group") {
        const header = document.createElement("div");
        header.className = "nava-select-group-label";
        header.textContent = item.label || "";
        menu.appendChild(header);
        return;
      }

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "nava-select-option";
      btn.setAttribute("role", "option");
      const isSelected = String(item.value) === String(selectedValue);
      btn.setAttribute("aria-selected", isSelected ? "true" : "false");
      if (isSelected) {
        btn.classList.add("is-selected");
      }
      if (item.disabled) {
        btn.disabled = true;
        btn.classList.add("is-disabled");
      }
      if (item.indent) {
        btn.classList.add("is-indented");
      }
      if (item.tooltip) {
        btn.setAttribute("data-tooltip", item.tooltip);
      }

      if (item.flag) {
        const flag = createFlagNode(item.flag);
        if (flag) {
          btn.appendChild(flag);
        }
      }

      const textWrap = document.createElement("span");
      textWrap.className = "nava-select-option-text";

      const titleSpan = document.createElement("span");
      titleSpan.className = "nava-select-option-label";
      titleSpan.textContent = item.label || "";
      textWrap.appendChild(titleSpan);

      if (item.subtext) {
        const subSpan = document.createElement("span");
        subSpan.className = "nava-select-option-sub";
        subSpan.textContent = item.subtext;
        textWrap.appendChild(subSpan);
      }

      btn.appendChild(textWrap);

      if (!item.disabled) {
        const optIdx = selectableNodes.length;
        selectableNodes.push(btn);
        btn.addEventListener("mouseenter", () => {
          setHighlight(optIdx, selectableNodes);
        });
        btn.addEventListener("click", (event) => {
          event.stopPropagation();
          selectItem(item, true);
        });
      }

      menu.appendChild(btn);
    });
  }

  function setHighlight(idx, nodes) {
    highlightedIndex = idx;
    nodes.forEach((n, i) => n.classList.toggle("is-highlighted", i === idx));
    if (idx >= 0 && nodes[idx]) {
      nodes[idx].scrollIntoView({ block: "nearest" });
    }
  }

  function selectItem(item, emit = true) {
    selectedValue = item.value;
    selectedLabelOverride = "";
    renderTrigger();
    renderMenu();
    close(true);
    if (emit && onChange) {
      onChange(item.value, item);
    }
  }

  async function open() {
    if (isDisabled || isOpen) {
      return;
    }
    for (const other of Array.from(openInstances)) {
      if (other !== api) {
        other.close();
      }
    }
    isOpen = true;
    openInstances.add(api);
    root.classList.add("is-open");
    trigger.setAttribute("aria-expanded", "true");
    if (onOpen) {
      try {
        await onOpen(api);
      } catch (_err) {}
    }
    renderMenu();
    const rect = root.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    root.classList.toggle("open-up", spaceBelow < 220 && rect.top > spaceBelow);
  }

  function close(focusTrigger = false) {
    if (!isOpen) {
      return;
    }
    isOpen = false;
    highlightedIndex = -1;
    openInstances.delete(api);
    root.classList.remove("is-open", "open-up");
    trigger.setAttribute("aria-expanded", "false");
    if (focusTrigger) {
      trigger.focus();
    }
  }

  trigger.addEventListener("click", (event) => {
    event.stopPropagation();
    if (isOpen) {
      close();
    } else {
      open();
    }
  });

  trigger.addEventListener("keydown", (event) => {
    if (isDisabled) {
      return;
    }
    if (!isOpen) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        open();
      }
      return;
    }
    const nodes = Array.from(menu.querySelectorAll(".nava-select-option:not(.is-disabled)"));
    if (nodes.length === 0) {
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = highlightedIndex < nodes.length - 1 ? highlightedIndex + 1 : 0;
      setHighlight(next, nodes);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const next = highlightedIndex > 0 ? highlightedIndex - 1 : nodes.length - 1;
      setHighlight(next, nodes);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (highlightedIndex >= 0 && nodes[highlightedIndex]) {
        nodes[highlightedIndex].click();
      } else {
        const opts = selectableOptions();
        if (opts[0]) {
          selectItem(opts[0], true);
        }
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      close(true);
    }
  });

  const api = {
    root,
    trigger,
    menu,
    get value() {
      return selectedValue;
    },
    set value(next) {
      selectedValue = next ?? "";
      selectedLabelOverride = "";
      renderTrigger();
      if (isOpen) {
        renderMenu();
      }
    },
    get disabled() {
      return isDisabled;
    },
    set disabled(next) {
      isDisabled = Boolean(next);
      renderTrigger();
      if (isDisabled) {
        close();
      }
    },
    setOptions(nextItems, nextValue) {
      items = Array.isArray(nextItems) ? nextItems : [];
      if (nextValue !== undefined) {
        selectedValue = nextValue ?? "";
      } else if (!findOptionByValue(selectedValue)) {
        const first = selectableOptions()[0];
        selectedValue = first ? first.value : "";
      }
      selectedLabelOverride = "";
      renderTrigger();
      renderMenu();
    },
    setPlaceholder(text) {
      placeholder = text || "";
      renderTrigger();
    },
    setDisplayLabel(text) {
      selectedLabelOverride = text || "";
      renderTrigger();
    },
    open,
    close,
  };

  if (Array.isArray(config.options)) {
    api.setOptions(config.options, config.value);
  } else {
    renderTrigger();
  }

  return api;
}
