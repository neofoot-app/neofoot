import assert from "node:assert/strict";
import test from "node:test";
import { extendedEnd, roomBrief, weekSpecial } from "../src/weeks.ts";

const room = { code: "ABC234", week_id: "2027-W01-POR", league_name: "Liga Portugal", format: "daily" };

test("the 100 million are only of the weekly league of that week", () => {
  assert.equal(weekSpecial("2027-W01-POR", "daily").starting_cash, 100_000_000);
  assert.equal(weekSpecial("2027-W01-POR", "lightning"), null);
  assert.equal(weekSpecial("2027-W02-FRA", "daily"), null);
  assert.equal(weekSpecial("2026-W53-ARG", "daily"), null);
  assert.equal(weekSpecial(undefined, "daily"), null);
});

test("every room has its rules, and the announcement only where there is one", () => {
  assert.match(roomBrief(room).announcement.text, /100 milhões/);
  for (const other of [{ ...room, format: "lightning" }, { ...room, week_id: "2027-W02-FRA" }]) {
    const brief = roomBrief(other);
    assert.equal(brief.announcement, null);
    assert.notEqual(brief.id, roomBrief(room).id);
    assert.equal(brief.sections.length, 5);
    assert.ok(brief.sections.every((s) => s.title && s.text));
  }
});

test("the league that goes on ends a week later, and only it", () => {
  assert.equal(new Date(extendedEnd("KZ33RP") * 1000).toISOString(), "2027-01-11T03:00:00.000Z");
  assert.equal(extendedEnd("ABC234"), null);
  const brief = roomBrief({ code: "KZ33RP", week_id: "2026-W53-ARG", league_name: "Liga Profesional Argentina", format: "daily" });
  assert.match(brief.announcement.text, /10 de janeiro/);
  assert.doesNotMatch(brief.sections[0].text, /domingo/);
});
