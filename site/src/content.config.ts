/** Docs pages are the Markdown files in docs/user (repo root). */
import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { z } from "astro/zod";

const docs = defineCollection({
  loader: glob({ pattern: "*.md", base: "../docs/user" }),
  schema: z.object({
    title: z.string().optional(),
    description: z.string().optional(),
    readingTime: z.number().optional(),
  }),
});

export const collections = { docs };
