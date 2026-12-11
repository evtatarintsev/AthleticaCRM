import { z } from "zod";

const AllFields = {
  type: z.literal("all"),
};
export type All = Readonly<z.output<z.ZodObject<typeof AllFields>>> & {
  readonly conditions: readonly Condition[];
};
export const AllSchema = z.object({
  ...AllFields,
  conditions: z.array(z.lazy((): z.ZodType<Condition> => ConditionSchema)).readonly(),
}).readonly();

const AllInputFields = {
  type: z.literal("all"),
};
export type AllInput = Readonly<z.output<z.ZodObject<typeof AllInputFields>>> & {
  readonly conditions: readonly ConditionInput[];
};
export const AllInputSchema = z.object({
  ...AllInputFields,
  conditions: z.array(z.lazy((): z.ZodType<ConditionInput> => ConditionInputSchema)).readonly(),
}).readonly();

export const CompareSchema = z
  .object({
    type: z.literal("compare"),
    value: z.uint32().nullable(),
  })
  .readonly();
export type Compare = z.output<typeof CompareSchema>;

export const CompareInputSchema = z
  .object({
    type: z.literal("compare"),
    value: z.uint32().nullable().optional(),
  })
  .readonly();
export type CompareInput = z.output<typeof CompareInputSchema>;

export type Condition = All | Compare;
export const ConditionSchema: z.ZodType<Condition> = z.discriminatedUnion("type", [AllSchema, CompareSchema]);

export type ConditionInput = AllInput | CompareInput;
export const ConditionInputSchema: z.ZodType<ConditionInput> = z.discriminatedUnion("type", [AllInputSchema, CompareInputSchema]);

/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
  "condition": {
    method: "POST",
    in: "body",
    request: ConditionInputSchema,
    out: "json",
    response: ConditionSchema,
  },
} as const;
