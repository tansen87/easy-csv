import appIcon from "@/assets/app-icon.png";
import { useLanguage } from "@/i18n";
import { useAppInfo } from "@/hooks/useAppInfo";

/** The product mark at the top of Settings > About. */
export function SettingsAboutCard() {
  const { t } = useLanguage();
  const info = useAppInfo(true);

  const versionLine = info
    ? `${t.aboutVersion} ${info.version}`
    : `${t.aboutVersion} —`;

  return (
    <div className="flex flex-col items-center rounded-lg bg-card px-5 py-6">
      <img
        src={appIcon}
        alt=""
        draggable={false}
        className="h-14 w-14 rounded-[14px] shadow-[0_1px_2px_rgba(0,0,0,0.08)] dark:shadow-none"
      />
      <h4 className="mt-3 text-[16px] font-medium leading-6 text-foreground">
        Easy Csv
      </h4>
      <p className="mt-1 font-mono text-[11.5px] tabular-nums text-muted-foreground">
        {versionLine}
      </p>
    </div>
  );
}
