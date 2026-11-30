export const REPOSITORY = "https://github.com/atahf/vmux";
export const DOWNLOADS = "/releases/";

export const DOCS = [
  { slug: "", title: "Getting started" },
  { slug: "platforms", title: "Platforms" },
  { slug: "your-data", title: "Your data" },
  { slug: "picture-in-picture", title: "Picture in picture" },
  { slug: "shortcuts", title: "Shortcuts" },
  { slug: "updates", title: "Updates" },
  { slug: "security", title: "Security" },
] as const;

export function docPath(slug: string): string {
  return slug ? `/docs/${slug}/` : "/docs/";
}
