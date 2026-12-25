import type { Attributes, ComputedCharacter, Skill } from "./types";

export function metatypeLabel(metatype: string, metavariant?: string | null): string {
  return metavariant ? `${metatype} (${metavariant})` : metatype;
}

const ATTRIBUTE_BY_CODE: Record<string, keyof Attributes> = {
  BOD: "body",
  AGI: "agility",
  REA: "reaction",
  STR: "strength",
  WIL: "willpower",
  LOG: "logic",
  INT: "intuition",
  CHA: "charisma",
  EDG: "edge",
  MAG: "magic",
  RES: "resonance",
};

/** Every skill the character can roll, with the attribute added. Skills held through a group take
 *  their attribute from the game data; without it they are listed with the rating alone. */
export function skillPools(
  { base, computed_attributes }: ComputedCharacter,
  gameSkills: { name: string; linked_attribute: string }[],
): { skill: Skill; pool: number }[] {
  const grouped: Skill[] = base.skill_groups.flatMap((group) =>
    group.skills
      .filter((name) => !base.skills.some((s) => s.name === name))
      .map((name) => ({
        id: name,
        name,
        linked_attribute: gameSkills.find((s) => s.name === name)?.linked_attribute ?? "",
        group: group.name,
        rating: group.rating,
        specializations: [],
        category: "",
        exotic: false,
      })),
  );
  return [...base.skills, ...grouped]
    .map((skill) => {
      const attribute = ATTRIBUTE_BY_CODE[skill.linked_attribute];
      const bonus = attribute ? (computed_attributes[attribute] ?? 0) : 0;
      return { skill, pool: skill.rating + bonus };
    })
    .sort((a, b) => a.skill.name.localeCompare(b.skill.name));
}
