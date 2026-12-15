import type { Person } from "../api";

/** People whose name, or a word of it, starts with the query. */
export function matching(people: Person[], query: string): Person[] {
  const q = query.toLowerCase();
  return people.filter((person) => {
    const name = person.name.toLowerCase();
    return name.startsWith(q) || name.split(/\s+/).some((word) => word.startsWith(q));
  });
}
