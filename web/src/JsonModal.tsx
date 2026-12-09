import { CopyOutlined } from "@ant-design/icons";
import { Button, Modal } from "antd";

import { prettyJson, tokenizeJson, type JsonTokenKind } from "./json";
import { MONO, palette } from "./palette";
import { useTheme } from "./theme";

/** A cell opened to be read whole: JSON laid out and coloured, any other text as it is, wrapped. */
export function JsonModal({ value, onClose }: { value: string | null; onClose: () => void }) {
  const { dark } = useTheme();
  const colors = palette(dark);
  const json = value === null ? null : prettyJson(value);
  const pretty = json ?? value;
  const color: Record<JsonTokenKind, string> = { key: colors.type, string: colors.string, number: colors.number, literal: colors.keyword, plain: colors.text };

  return (
    <Modal
      open={pretty !== null}
      title={pretty === null ? "Text" : "JSON"}
      width="min(1100px, 92vw)"
      destroyOnHidden
      onCancel={onClose}
      footer={
        <Button icon={<CopyOutlined aria-hidden />} onClick={() => pretty !== null && void navigator.clipboard.writeText(pretty)}>
          Copy
        </Button>
      }
    >
      <pre aria-label={json === null ? "Cell text" : "JSON text"} style={{ margin: 0, maxHeight: "72vh", overflow: "auto", fontFamily: MONO, fontSize: 12, lineHeight: 1.6, whiteSpace: json === null ? "pre-wrap" : "pre", wordBreak: json === null ? "break-word" : undefined }}>
        {json !== null ? tokenizeJson(json).map((token, index) => <span key={index} style={{ color: color[token.kind] }}>{token.text}</span>) : value}
      </pre>
    </Modal>
  );
}
