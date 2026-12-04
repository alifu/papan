import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "./api";
import { isDirty, useJourneyDraftStore } from "./journeyDraftStore";
import { newJourney } from "./journeyModel";

vi.mock("./api");
const KEY = "c1/a";
const entry = () => useJourneyDraftStore.getState().entries[KEY]!;

describe("journeyDraftStore", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useJourneyDraftStore.setState(useJourneyDraftStore.getInitialState(), true);
    vi.mocked(api.readJourney).mockResolvedValue(newJourney("A"));
  });

  it("reads a journey, and keeps unsaved edits when read again", async () => {
    await useJourneyDraftStore.getState().load("c1", "a");
    useJourneyDraftStore.getState().add(KEY, "delay");
    expect(isDirty(entry())).toBe(true);
    await useJourneyDraftStore.getState().load("c1", "a");
    expect(entry().draft.nodes).toHaveLength(2);
  });

  it("remembers why a journey could not be read", async () => {
    vi.mocked(api.readJourney).mockRejectedValue({ code: "io", message: "Bad file." });
    await useJourneyDraftStore.getState().load("c1", "a");
    expect(useJourneyDraftStore.getState().failures[KEY]).toBe("Bad file.");
    useJourneyDraftStore.getState().drop(KEY);
    expect(useJourneyDraftStore.getState().failures[KEY]).toBeUndefined();
  });
});
