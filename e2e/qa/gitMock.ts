import type { Page } from "@playwright/test";

/** A repository with one change, one conflict and two branches, so every Git control has something to act on. */
export async function installGitFake(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const w = window as unknown as { __handlers: Record<string, (a: unknown) => unknown> };
    const status = {
      git_available: true, is_repo: true, branch: "main", upstream: "origin/main", ahead: 1, behind: 1, merging: true, unsafe_config: null,
      files: [
        { path: "health.http.yaml", index: ".", worktree: "M", conflicted: false },
        { path: "auth/login.http.yaml", index: "U", worktree: "U", conflicted: true },
      ],
    };
    Object.assign(w.__handlers, {
      git_status: () => status,
      git_init: () => status,
      git_clone: () => null,
      git_diff: () => "@@ -1 +1 @@\n-url: a\n+url: b\n",
      git_commit: () => ({ message: "Committed." }),
      git_pull: () => ({ message: "Pulled." }),
      git_push: () => ({ message: "Pushed." }),
      git_branches: () => [{ name: "main", current: true }, { name: "feature", current: false }],
      git_switch: () => ({ ...status, branch: "feature" }),
      git_create_branch: () => ({ ...status, branch: "new" }),
      git_resolve: () => ({ ...status, files: [status.files[0]] }),
    });
  });
}
