import { execFileSync } from "node:child_process";

const PULL_REQUESTS = "https://github.com/atahf/vmux/pull";
const SQUASH_MERGE_SUBJECT_ENDING_IN_ITS_PULL_REQUEST = /\(#(\d+)\)$/;

function pullRequestThatAdded(commit) {
  if (!commit) return undefined;
  try {
    const subject = execFileSync("git", ["log", "-1", "--format=%s", commit], {
      encoding: "utf8",
    }).trim();
    return SQUASH_MERGE_SUBJECT_ENDING_IN_ITS_PULL_REQUEST.exec(subject)?.[1];
  } catch {
    return undefined;
  }
}

function getReleaseLine(changeset) {
  const [firstLine, ...moreLines] = changeset.summary.split("\n").map((line) => line.trimEnd());
  const pullRequest = pullRequestThatAdded(changeset.commit);
  const link = pullRequest ? ` ([#${pullRequest}](${PULL_REQUESTS}/${pullRequest}))` : "";
  const rest = moreLines.map((line) => `  ${line}`).join("\n");
  return `- ${firstLine}${link}${rest ? `\n${rest}` : ""}`;
}

function getDependencyReleaseLine() {
  return "";
}

export default { getReleaseLine, getDependencyReleaseLine };
