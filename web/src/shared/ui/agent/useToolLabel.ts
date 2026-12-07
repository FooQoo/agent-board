import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { EXTERNAL_TOOL_PREFIX, isExternalTool, loadProviderLabels } from '../../model/providers';

/**
 * The name of an agent's tool: a built-in tool has a translated name, an external provider has
 * the label the user gave it (its id until the registry has been read, or when it is gone).
 */
export function useToolLabel(tool: string | null): string {
  const { t } = useTranslation();
  const external = tool !== null && isExternalTool(tool);
  const [labels, setLabels] = useState<Map<string, string> | null>(null);
  useEffect(() => {
    if (!external) return;
    let active = true;
    void loadProviderLabels().then((loaded) => {
      if (active) setLabels(loaded);
    });
    return () => {
      active = false;
    };
  }, [external]);
  if (tool === null) return '';
  if (!external) return t(`agentConnection.tool.${tool}`);
  return labels?.get(tool) ?? tool.slice(EXTERNAL_TOOL_PREFIX.length);
}
