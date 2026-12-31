/** Human-readable xan command equivalent of the structural steps (design 097 §7.5). */

import type { PipelineStep } from "@/types/xan";
import { serializeStepParams } from "@/hooks/execution/serializeStepParams";

function quoteArg(value: string): string {
  if (value === "") return '""';
  if (/^[A-Za-z0-9_.,:/@%+=;-]+$/.test(value)) return value;
  return `"${value.replace(/"/g, '\\"')}"`;
}

export function buildEquivalentXanCommand(steps: PipelineStep[]): string {
  const chains = steps
    .filter((step) => step.command.id !== "output")
    .map((step) => {
      const parameterMeta = Array.isArray(step.command.parameters)
        ? step.command.parameters
        : [];
      const metadata = new Map(
        parameterMeta.map((param) => [param.name, param]),
      );
      const tokens = [`xan ${step.command.name}`];
      const entries =
        parameterMeta.length > 0
          ? serializeStepParams(step)
          : Object.entries(step.parameters || {}).map(([name, value]) => ({
              name,
              value: String(value ?? ""),
              isPositional: false,
            }));
      for (const param of entries) {
        const meta = metadata.get(param.name);
        const raw = String(param.value ?? "").trim();
        const flag = meta?.flag || param.name;
        if (meta?.isPositional || param.isPositional) {
          if (raw !== "") tokens.push(quoteArg(raw));
          continue;
        }
        if (meta?.type === "flag") {
          if (raw === "true" || raw === "1") tokens.push(`--${flag}`);
          continue;
        }
        if (raw === "") continue;
        tokens.push(`--${flag}`, quoteArg(raw));
      }
      return tokens.join(" ");
    });
  return chains.length > 0 ? chains.join(" | ") : "xan";
}
