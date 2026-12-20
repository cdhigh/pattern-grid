declare module 'craft:plugin/commands@0.2.0' {
  export function run(command: string, args: string): string;
}

declare module 'craft:plugin/log@0.2.0' {
  export type Level = 'debug' | 'info' | 'warn' | 'error';
  export function log(level: Level, message: string): void;
}

declare module 'craft:plugin/control@0.2.0' {
  export function cancelled(): boolean;
  export function progress(fraction: number, message: string): void;
}
