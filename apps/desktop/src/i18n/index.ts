// Internacionalização. pt-BR é o idioma padrão e completo; en/es cobrem a
// navegação e rótulos principais e caem para pt-BR quando faltar uma chave.
import ptBR from "./pt-BR.json";
import en from "./en.json";
import es from "./es.json";

type Dict = Record<string, string>;
const dicts: Record<string, Dict> = { "pt-BR": ptBR, en, es };
let current = "pt-BR";

export function setLang(lang: string) {
  current = dicts[lang] ? lang : "pt-BR";
}
export function getLang() {
  return current;
}

export function t(key: string, vars?: Record<string, string | number>): string {
  let s = dicts[current]?.[key] ?? ptBR[key as keyof typeof ptBR] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
  return s;
}
