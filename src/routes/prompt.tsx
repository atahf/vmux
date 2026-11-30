import { createFileRoute } from "@tanstack/react-router";

import { ResumePrompt } from "@/components/prompt/ResumePrompt";
import { useHubState } from "@/hooks/useHubState";
import { usePlatformIcons } from "@/hooks/usePlatformIcons";
import { findShownPlatform } from "@/lib/platforms";

export const Route = createFileRoute("/prompt")({ component: Prompt });

function Prompt() {
  const state = useHubState();
  const icons = usePlatformIcons();
  if (!state.resume) return null;

  const { resume } = state;
  return (
    <ResumePrompt
      platform={findShownPlatform(state.platforms, icons, resume.platformId)}
      pageLeftLastTime={resume.label}
    />
  );
}
