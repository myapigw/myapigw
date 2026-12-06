// 一个能写代码的编辑器。
//
// **不引 CodeMirror。** 一个 bundle 换来的只是行号和高亮，而这里要的是：
// 等宽字体、行号、Tab 缩进、当前行看得出。��些自己写反而更小更好控。

import { useMemo, useRef } from "react";

type Props = {
  value: string;
  onChange?: (value: string) => void;
  readOnly?: boolean;
  placeholder?: string;
  minRows?: number;
};

export default function Editor({
  value,
  onChange,
  readOnly = false,
  placeholder,
  minRows = 12,
}: Props) {
  const textarea = useRef<HTMLTextAreaElement>(null);

  const gutter = useMemo(() => {
    const count = value.split("\n").length;
    return Array.from({ length: count }, (_, i) => i + 1).join("\n");
  }, [value]);

  // Tab 插两个空格，而不是把焦点跳走 —— 写代码的人最恨这个。
  const onKeyDown = (event: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== "Tab" || readOnly) return;
    event.preventDefault();
    const element = event.currentTarget;
    const { selectionStart, selectionEnd } = element;
    const next = `${value.slice(0, selectionStart)}  ${value.slice(selectionEnd)}`;
    onChange?.(next);
    requestAnimationFrame(() => {
      element.selectionStart = element.selectionEnd = selectionStart + 2;
    });
  };

  const onScroll = (event: React.UIEvent<HTMLTextAreaElement>) => {
    const gutterElement = event.currentTarget.previousElementSibling;
    if (gutterElement) gutterElement.scrollTop = event.currentTarget.scrollTop;
  };

  return (
    <div className="editor">
      <pre className="gutter" aria-hidden="true">
        {gutter}
      </pre>
      <textarea
        ref={textarea}
        value={value}
        readOnly={readOnly}
        spellCheck={false}
        placeholder={placeholder}
        rows={minRows}
        onChange={(e) => onChange?.(e.target.value)}
        onKeyDown={onKeyDown}
        onScroll={onScroll}
      />
    </div>
  );
}
