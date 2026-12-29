const languageToFlag = {
  fa: "ir",
  en: "gb",
  ru: "ru",
  uk: "ua",
  ar: "sa",
  zh: "cn",
  yue: "hk",
  hi: "in",
  ur: "pk",
  mr: "in",
  es: "es",
  pt: "pt",
  it: "it",
  fr: "fr",
  de: "de",
  bn: "bd",
  id: "id",
  ms: "my",
  ja: "jp",
  te: "in",
  ta: "in",
  kn: "in",
  ml: "in",
  tr: "tr",
  az: "az",
  vi: "vn",
  ko: "kr",
  th: "th",
  lo: "la",
  am: "et",
  my: "mm",
  pl: "pl",
  cs: "cz",
  sk: "sk",
  uz: "uz",
  ro: "ro",
  sq: "al",
  nl: "nl",
  af: "za",
  sv: "se",
  da: "dk",
  nb: "no",
  nn: "no",
  is: "is",
  km: "kh",
  kk: "kz",
  ky: "kg",
  el: "gr",
  hu: "hu",
  fi: "fi",
  et: "ee",
  sr: "rs",
  bg: "bg",
  hr: "hr",
  sl: "si",
  bs: "ba",
  mk: "mk",
  tg: "tj",
  he: "il",
  tk: "tm",
  hy: "am",
  ka: "ge",
  mn: "mn",
  be: "by",
  lt: "lt",
  lv: "lv",
};

export function resolveFlagCode(slug) {
  if (!slug) {
    return null;
  }
  const normalized = String(slug).trim().toLowerCase();
  if (languageToFlag[normalized]) {
    return languageToFlag[normalized];
  }
  const firstPart = normalized.split("-")[0];
  return languageToFlag[firstPart] || null;
}

export function renderLanguageBadge(slug, fallbackLabel) {
  const flagCode = resolveFlagCode(slug);
  if (flagCode) {
    return `<div class="lang-code has-flag" title="${slug}"><span class="flag-icon flag-${flagCode}"></span></div>`;
  }
  const text = fallbackLabel || slug;
  return `<div class="lang-code">${text}</div>`;
}
