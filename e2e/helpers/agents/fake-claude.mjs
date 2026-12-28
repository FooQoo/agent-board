// A fake `claude`. It answers the plugin commands that `agboard setup` and `agboard update` run (plugin.mjs).
import { pluginCommand } from './plugin.mjs';

pluginCommand('claude', process.argv.slice(2));
