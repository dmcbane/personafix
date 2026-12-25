export function metatypeLabel(metatype: string, metavariant?: string | null): string {
  return metavariant ? `${metatype} (${metavariant})` : metatype;
}
