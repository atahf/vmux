import { PromptBar } from "@/components/prompt/PromptBar";
import { send } from "@/lib/hub";
import type { ShownPlatformUnlessTheHubDroppedIt } from "@/lib/platforms";

type Props = {
  platform: ShownPlatformUnlessTheHubDroppedIt;
  pageLeftLastTime: string;
};

export function ResumePrompt({ platform, pageLeftLastTime }: Props) {
  return (
    <PromptBar
      platform={platform}
      title="Go back to where you left off?"
      detail={pageLeftLastTime}
      action={{ label: "Go back", run: () => send({ type: "answerResume", accept: true }) }}
      onDismiss={() => send({ type: "answerResume", accept: false })}
    />
  );
}
