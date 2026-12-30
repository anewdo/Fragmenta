import { colorScheme, Text, View } from "nsh";
import { Button as Press, Input } from "nsh/base";
import { message, settings } from "./store";

const light = {
  bg: "#f4f6f9", panel: "#ffffff", soft: "#e6efff", ink: "#202d41", muted: "#66778b",
  line: "#dfe5ee", accent: "#285fbd", onAccent: "#ffffff", danger: "#bf3542",
};
const themes = {
  Light: light,
  Dark: {
    bg: "#191e26", panel: "#222933", soft: "#303e55", ink: "#edf2f8", muted: "#a6b5c9",
    line: "#354152", accent: "#91baff", onAccent: "#11223b", danger: "#ff99a5",
  },
  LiteraryGreen: {
    ...light, bg: "#ecf1e9", panel: "#f9fbf6", soft: "#dbe8db", ink: "#20372c",
    line: "#d5dfd3", muted: "#607468", accent: "#28624e",
  },
  Ceramic: {
    ...light, bg: "#f6ede6", panel: "#fffcf7", soft: "#f4e0d2", ink: "#432d23",
    line: "#eadbd0", muted: "#886e60", accent: "#a54b2d",
  },
};

export function palette() {
  const name = settings().theme;
  return name === "Auto" ? (colorScheme() === "dark" ? themes.Dark : light) : themes[name];
}

interface ButtonProps {
  label: string;
  onPress: () => void;
  primary?: boolean;
  danger?: boolean;
  disabled?: boolean;
}

export function Button(props: ButtonProps) {
  return (
    <Press accessibilityLabel={props.label} onPress={props.onPress} disabled={props.disabled}
      class="items-center justify-center rounded-md px-3 py-2 hover:opacity-80 active:opacity-60 disabled:opacity-40"
      style={{ backgroundColor: props.primary ? palette().accent : palette().bg }}>
      <Text style={{ numberOfLines: 1, fontSize: 13,
        color: props.primary ? palette().onAccent : props.danger ? palette().danger : palette().ink }}>
        {props.label}
      </Text>
    </Press>
  );
}

export function Field(props: {
  id?: string;
  value: string;
  placeholder: string;
  onChange: (text: string) => void;
  onSubmit?: () => void;
}) {
  return (
    <Input testID={props.id} value={props.value} onChange={({ value }) => props.onChange(value)}
      placeholder={props.placeholder} onSubmit={() => props.onSubmit?.()}
      class="flex-1 rounded-md border px-3 py-2"
      style={{ color: palette().ink, backgroundColor: palette().panel, borderColor: palette().line, fontSize: 14 }} />
  );
}

export function Notice() {
  return (
    <View>
      <If when={!!message()}>
        <Press class="px-3 py-2" style={{ backgroundColor: palette().soft }} onPress={() => message.set("")}>
          <Text style={{ color: palette().ink, fontSize: 13 }}>{message()}</Text>
        </Press>
      </If>
    </View>
  );
}
