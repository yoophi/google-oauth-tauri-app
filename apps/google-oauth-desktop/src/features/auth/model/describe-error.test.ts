import { describe, expect, it } from "vitest";
import { describeAuthError } from "./describe-error";

describe("describeAuthError", () => {
  it("turns a denied consent response into an actionable message", () => {
    expect(describeAuthError("access_denied")).toContain("취소");
  });

  it("keeps an unexpected backend message", () => {
    expect(describeAuthError("network unavailable")).toBe("network unavailable");
  });
});

