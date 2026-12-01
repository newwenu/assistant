import { useEffect, useMemo, useState } from "react";
import { Descriptions, Button, Typography } from "antd";
import { settingService } from "../../services/settingService";
import { useTranslation } from "react-i18next";
import type { FieldSchema } from "../core/types/fieldSchema";
import type { BuildInfoDto } from "@/types/protocol.contract";
import { SettingsSection } from "../shared/layout/SettingsSection";
import { SettingsPageShell } from "../shared/layout/SettingsPageShell";

/// `builtAt` 是 UTC ISO8601，按本地时区只取日期；解析失败时原样返回。
function formatBuildDate(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? iso : date.toLocaleDateString();
}

export const AboutSettings: React.FC = () => {
  const { t } = useTranslation();
  const [buildInfo, setBuildInfo] = useState<BuildInfoDto | null>(null);
  const [rustcVersion, setRustcVersion] = useState("");

  const fieldSchemas = useMemo<FieldSchema[]>(
    () => [
      {
        key: "app_name",
        type: "readonly",
        label: t("settings.about.field.app_name.label"),
      },
      {
        key: "version",
        type: "readonly",
        label: t("settings.about.field.version.label"),
        copyable: true,
      },
      {
        key: "built_at",
        type: "readonly",
        label: t("settings.about.field.built_at.label"),
        copyable: true,
      },
      {
        key: "rust_toolchain",
        type: "readonly",
        label: t("settings.about.field.rust_toolchain.label"),
        copyable: true,
      },
      {
        key: "tech_stack",
        type: "readonly",
        label: t("settings.about.field.tech_stack.label"),
      },
      {
        key: "license",
        type: "readonly",
        label: t("settings.about.field.license.label"),
      },
    ],
    [t],
  );

  const fieldValues = useMemo(
    () => ({
      app_name: t("settings.about.app_name_value"),
      version: buildInfo?.version ?? "-",
      built_at: buildInfo ? formatBuildDate(buildInfo.builtAt) : "-",
      rust_toolchain: rustcVersion || "-",
      tech_stack: t("settings.about.tech_stack_value"),
      license: t("settings.about.license_value"),
    }),
    [t, buildInfo, rustcVersion],
  );

  useEffect(() => {
    settingService
      .getBuildInfo()
      .then((info) => setBuildInfo(info))
      .catch(() => setBuildInfo(null));
    settingService
      .getRustcVersion()
      .then((v) => setRustcVersion(v))
      .catch(() => setRustcVersion("-"));
  }, []);

  return (
    <SettingsPageShell>
      <SettingsSection id="about-main" style={{ marginTop: 0 }}>
        <Descriptions column={1} bordered size="small">
          {fieldSchemas.map((schema) => (
            <Descriptions.Item key={schema.key} label={schema.label}>
              {schema.copyable ? (
                <Typography.Text copyable>
                  {fieldValues[schema.key as keyof typeof fieldValues]}
                </Typography.Text>
              ) : (
                fieldValues[schema.key as keyof typeof fieldValues]
              )}
            </Descriptions.Item>
          ))}
        </Descriptions>
        <div style={{ marginTop: 16, textAlign: "center" }}>
          <Button type="default" disabled>
            {t("settings.about.check_update")}
          </Button>
        </div>
      </SettingsSection>
    </SettingsPageShell>
  );
};
