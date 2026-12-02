import { describe, expect, it } from "vitest";
import { energyCost, fmtCoin, fmtDuration, fmtHashrate } from "./format";
import { t, setLang } from "../i18n";

describe("formatação", () => {
  it("hashrate com unidades", () => {
    expect(fmtHashrate(950)).toBe("950 H/s");
    expect(fmtHashrate(2500)).toBe("2,5 kH/s");
    expect(fmtHashrate(null)).toBe("—");
  });
  it("duração", () => {
    expect(fmtDuration(65)).toBe("1 min 5 s");
    expect(fmtDuration(3700)).toBe("1 h 1 min");
  });
  it("custo de energia segue a fórmula W/1000 × h × tarifa", () => {
    expect(energyCost(65, 24, 0.9)).toBeCloseTo(1.404, 6);
  });
  it("moeda minerada", () => {
    expect(fmtCoin(0.000432)).toContain("XMR");
  });
});

describe("i18n", () => {
  it("pt-BR é padrão e en/es fazem fallback", () => {
    expect(t("nav.dashboard")).toBe("Painel");
    setLang("en");
    expect(t("nav.dashboard")).toBe("Dashboard");
    setLang("es");
    expect(t("nav.dashboard")).toBe("Panel");
    expect(t("help.title")).not.toBe("help.title");
    setLang("pt-BR");
  });
});
