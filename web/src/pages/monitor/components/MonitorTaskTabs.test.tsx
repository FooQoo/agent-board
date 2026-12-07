import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import '../../../shared/i18n';
import { withMonitorFixtureData } from '../fixture-provider';
import { createMonitorFixture, createMonitorFixtureProps } from '../mock';
import { unconnectedMonitorReadResolvers } from '../contracts';
import { TaskAcceptanceTab } from './MonitorTaskTabs';

describe('TaskAcceptanceTab', () => {
  it('says the conditions cannot be read when the card says so, as the board does', async () => {
    const fixture = createMonitorFixture();
    const item = createMonitorFixtureProps(fixture).doing[0];
    if (!item) throw new Error('the fixture has no Doing task');
    render(
      withMonitorFixtureData(
        fixture,
        <TaskAcceptanceTab
          item={{ ...item, task: { ...item.task, acceptanceError: true } }}
          resolvers={unconnectedMonitorReadResolvers}
        />,
      ),
    );
    expect(await screen.findByText('Acceptance conditions cannot be read')).toBeTruthy();
  });
});
