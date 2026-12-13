import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { ToastRegion } from '@/components/ui/Toast';
import { NetworkPage } from '@/features/network/NetworkPage';
import { ServicesPage } from '@/features/services/ServicesPage';
import { resetPhase2PreviewState } from '@/lib/phase2Ipc';
import { resetPhase3PreviewState } from '@/lib/phase3Ipc';
import { resetPhase4PreviewState } from '@/lib/phase4Ipc';
import {
  INITIAL_GROUP,
  applyLanguageToDocument,
  applyThemeToDocument,
  useAppStore,
} from '@/stores/useAppStore';

function resetAllState(): void {
  resetPhase2PreviewState();
  resetPhase3PreviewState();
  resetPhase4PreviewState();
  useAppStore.setState({
    theme: 'light',
    language: 'en',
    sidebarCollapsed: false,
    activeRoute: 'services',
    activeGroup: { ...INITIAL_GROUP },
    masterPowerOn: true,
    activeDrawer: 'none',
    reduceMotion: false,
    siteCount: 6,
    stackRevision: 0,
    selectedSiteId: null,
    selectedSiteDomain: null,
    toasts: [],
  });
  applyThemeToDocument('light');
  applyLanguageToDocument('en');
}

describe('Phase 4 Frontend UI Verification: Services/Custom Modules (11/43) & Network Hub (33/34/35)', () => {
  beforeEach(() => {
    resetAllState();
  });

  it(
    '1. Services + Custom Modules (11, 43 — AC-SVC-04): renders 9 Bundled Tools strip, Embedded HTTP/FTP quick controls, enforces separate Executable + Args[] in 43 modal, blocks cmd.exe, and creates valid custom module',
    async () => {
      const user = userEvent.setup();
      render(
        <>
          <ServicesPage />
          <ToastRegion />
        </>,
      );

      // Wait for catalog & Phase 4 sections to hydrate
      await waitFor(() => {
        expect(screen.getByTestId('services-catalog-grid')).toBeInTheDocument();
        expect(screen.getByTestId('bundled-tools-section')).toBeInTheDocument();
      });

      // Exact 33 built-in services + 9 Bundled Developer Tools strip
      expect(screen.getByTestId('services-total-badge')).toHaveTextContent('33 built-in modules');
      expect(screen.getByTestId('bundled-tools-count-badge')).toHaveTextContent('9 tools');
      const expectedToolIds = [
        'dbgate',
        'phpmyadmin',
        'adminer',
        'pgadmin-ui',
        'mongo-ui',
        'tableplus',
        'git-gh',
        'cloudflared',
        'mkcert',
      ];
      for (const toolId of expectedToolIds) {
        expect(screen.getByTestId(`bundled-tool-card-${toolId}`)).toBeInTheDocument();
      }

      // Embedded HTTP (:8080) & Embedded FTP (:2121) quick controls
      const httpCard = screen.getByTestId('embedded-http-card');
      expect(within(httpCard).getByText('http://127.0.0.1:8080')).toBeInTheDocument();
      expect(within(httpCard).getByText('Stopped')).toBeInTheDocument();
      await user.click(screen.getByTestId('embedded-http-toggle-btn'));
      await waitFor(() => {
        expect(within(httpCard).getByText('Running')).toBeInTheDocument();
      });
      await user.click(screen.getByTestId('embedded-http-toggle-btn'));
      await waitFor(() => {
        expect(within(httpCard).getByText('Stopped')).toBeInTheDocument();
      });

      const ftpCard = screen.getByTestId('embedded-ftp-card');
      expect(within(ftpCard).getByText('ftp://127.0.0.1:2121')).toBeInTheDocument();
      await user.click(screen.getByTestId('embedded-ftp-toggle-btn'));
      await waitFor(() => {
        expect(within(ftpCard).getByText('Running')).toBeInTheDocument();
      });
      await user.click(screen.getByTestId('embedded-ftp-toggle-btn'));
      await waitFor(() => {
        expect(within(ftpCard).getByText('Stopped')).toBeInTheDocument();
      });

      // Open 43 Custom Module modal -> verify separate Executable + dynamic Args[] builder
      await user.click(screen.getByTestId('add-custom-module-btn'));
      const dialog = await screen.findByRole('dialog');
      expect(dialog).toBeInTheDocument();

      const labelInput = within(dialog).getByTestId('custom-module-label-input');
      const exeInput = within(dialog).getByTestId('custom-module-executable-input');
      const argsBuilder = within(dialog).getByTestId('custom-module-args-builder');
      expect(within(argsBuilder).getByTestId('custom-module-arg-input-0')).toBeInTheDocument();

      // Dynamic Args[] add row button works cleanly (separate argv tokens, never single shell string)
      await user.click(within(argsBuilder).getByTestId('custom-module-add-arg-btn'));
      expect(within(argsBuilder).getByTestId('custom-module-arg-input-1')).toBeInTheDocument();

      // Block cmd.exe with ERR_SHELL_INVOCATION_FORBIDDEN
      await user.type(labelInput, 'Unsafe Shell Attempt');
      await user.type(exeInput, 'cmd.exe');
      await user.click(within(dialog).getByTestId('custom-module-submit-btn'));
      expect(within(dialog).getByRole('alert')).toHaveTextContent(
        /ERR_SHELL_INVOCATION_FORBIDDEN/i,
      );
      expect(screen.getByRole('dialog')).toBeInTheDocument();

      // Replace with valid direct binary + discrete Args[] + port + healthcheck -> saves and displays in list
      await user.clear(labelInput);
      await user.type(labelInput, 'QA Static Relay');
      await user.clear(exeInput);
      await user.type(exeInput, 'C:\\MyEnv\\tools\\relay\\relay.exe');
      await user.type(within(argsBuilder).getByTestId('custom-module-arg-input-0'), 'serve');
      await user.type(
        within(argsBuilder).getByTestId('custom-module-arg-input-1'),
        '--port=4545',
      );
      await user.type(within(dialog).getByTestId('custom-module-port-input'), '4545');
      await user.type(
        within(dialog).getByTestId('custom-module-healthcheck-input'),
        'http://127.0.0.1:4545/health',
      );
      await user.click(within(dialog).getByTestId('custom-module-submit-btn'));

      await waitFor(() => {
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });

      const customSection = screen.getByTestId('custom-modules-section');
      expect(within(customSection).getByText('QA Static Relay')).toBeInTheDocument();
      expect(
        within(customSection).getByText('C:\\MyEnv\\tools\\relay\\relay.exe'),
      ).toBeInTheDocument();
      expect(within(customSection).getByText(':4545')).toBeInTheDocument();
      expect(within(customSection).getByText('--port=4545')).toBeInTheDocument();
    },
    15000,
  );

  it(
    '2. Network Hub Tab 1 — Tunnels (33 — AC-NET-03): detects APP_DEBUG=true on shop.test (disabling Start until acknowledged), blocks DB port :3306, starts Quick Tunnel, renders QR inside .myenv-qr-frame via <img src="data:image/svg+xml..." />, and Stop all tunnels clears active sessions',
    async () => {
      const user = userEvent.setup();
      render(
        <>
          <NetworkPage />
          <ToastRegion />
        </>,
      );

      // Tab 1 (Tunnels) is active by default and detects APP_DEBUG=true on shop.test
      const debugBanner = await screen.findByTestId('tunnel-app-debug-warning-banner');
      expect(debugBanner).toBeInTheDocument();
      expect(debugBanner).toHaveTextContent(/APP_DEBUG=true/i);

      const startBtn = screen.getByTestId('tunnel-start-btn');
      expect(startBtn).toBeDisabled();

      // Switch to DB port :3306 -> hard-blocked banner renders and Start stays disabled
      const urlInput = screen.getByTestId('tunnel-local-url-input');
      await user.clear(urlInput);
      await user.type(urlInput, 'http://127.0.0.1:3306');

      const dbBlockedBanner = await screen.findByTestId('tunnel-db-port-blocked-banner');
      expect(dbBlockedBanner).toBeInTheDocument();
      expect(dbBlockedBanner).toHaveTextContent(/3306/);
      expect(startBtn).toBeDisabled();

      // Restore shop.test target -> APP_DEBUG guard returns, acknowledge checkbox enables Start
      await user.clear(urlInput);
      await user.type(urlInput, 'http://shop.test');

      const ackCheckbox = await screen.findByTestId('tunnel-app-debug-ack-checkbox');
      expect(startBtn).toBeDisabled();
      await user.click(ackCheckbox);
      expect(startBtn).toBeEnabled();

      // Start Quick Tunnel -> active count updates + Mobile QR renders inside .myenv-qr-frame as data:image/svg+xml img
      await user.click(startBtn);

      await waitFor(() => {
        expect(screen.getByTestId('network-active-tunnels-badge')).toHaveTextContent(
          '1 active tunnels',
        );
      });

      const qrFrame = await screen.findByTestId('tunnel-qr-frame');
      expect(qrFrame).toHaveClass('myenv-qr-frame');
      const qrImg = within(qrFrame).getByTestId('tunnel-qr-image');
      expect(qrImg.tagName).toBe('IMG');
      const qrSrc = qrImg.getAttribute('src') ?? '';
      expect(qrSrc).toMatch(/^data:image\/svg\+xml;charset=utf-8,/);
      const decodedSvg = decodeURIComponent(qrSrc.replace('data:image/svg+xml;charset=utf-8,', ''));
      expect(decodedSvg).toContain('#0F1729');
      expect(decodedSvg).toContain('#FFFFFF');

      // Stop all tunnels clears active sessions
      const stopAllBtn = screen.getByTestId('tunnel-stop-all-btn');
      expect(stopAllBtn).toBeEnabled();
      await user.click(stopAllBtn);

      await waitFor(() => {
        expect(screen.getByTestId('network-active-tunnels-badge')).toHaveTextContent(
          '0 active tunnels',
        );
        expect(stopAllBtn).toBeDisabled();
      });
    },
    15000,
  );

  it(
    '3. Network Hub Tab 2 — Visual Hosts & Local DNS :53 (34 — AC-NET-01): renders separated Managed vs Custom tables, saves hosts, flushes DNS, manages Hosts Profile, and toggles Local DNS :53 with NIC snapshot armed & Restore NIC DNS',
    async () => {
      const user = userEvent.setup();
      render(
        <>
          <NetworkPage />
          <ToastRegion />
        </>,
      );

      // Navigate to Tab 2: Hosts & Local DNS :53
      await user.click(screen.getByRole('tab', { name: /Hosts & Local DNS :53/i }));
      await screen.findByTestId('network-hosts-dns-tab');

      // Strictly separated Managed vs Custom tables
      const managedBlock = screen.getByTestId('hosts-managed-block');
      const customBlock = screen.getByTestId('hosts-custom-block');
      expect(managedBlock).toBeInTheDocument();
      expect(customBlock).toBeInTheDocument();

      await waitFor(() => {
        expect(within(managedBlock).getByDisplayValue('shop.test')).toBeInTheDocument();
        expect(within(customBlock).getByDisplayValue('localhost')).toBeInTheDocument();
      });

      // Add a managed host entry & save hosts
      await user.type(screen.getByTestId('hosts-new-managed-hostname'), 'billing.test');
      await user.click(screen.getByTestId('hosts-add-managed-btn'));
      expect(within(managedBlock).getByDisplayValue('billing.test')).toBeInTheDocument();

      await user.click(screen.getByTestId('hosts-save-btn'));
      await waitFor(() => {
        expect(screen.getByText('Hosts file updated')).toBeInTheDocument();
      });

      // Trigger Flush DNS
      await user.click(screen.getByTestId('hosts-flush-dns-btn'));
      await waitFor(() => {
        expect(screen.getByText('DNS cache flushed')).toBeInTheDocument();
      });

      // Hosts Profile save -> apply -> delete
      await user.type(screen.getByTestId('hosts-profile-name-input'), 'QA Billing Stack');
      await user.type(screen.getByTestId('hosts-profile-desc-input'), 'Billing verification');
      await user.click(screen.getByTestId('hosts-save-profile-btn'));

      const profilesSection = screen.getByTestId('hosts-profiles-section');
      await waitFor(() => {
        expect(within(profilesSection).getByText('QA Billing Stack')).toBeInTheDocument();
      });

      const newProfileCard = screen.getByTestId('hosts-profile-card-profile-3');
      await user.click(within(newProfileCard).getByTestId('hosts-profile-apply-profile-3'));
      await waitFor(() => {
        expect(screen.getByText('Hosts profile applied')).toBeInTheDocument();
      });

      await user.click(within(newProfileCard).getByTestId('hosts-profile-delete-profile-3'));
      await waitFor(() => {
        expect(screen.queryByTestId('hosts-profile-card-profile-3')).not.toBeInTheDocument();
      });

      // Toggle Local Wildcard DNS :53 -> NIC snapshot armed -> Restore NIC DNS
      const dnsSwitch = screen.getByTestId('dns-toggle-switch');
      expect(screen.getByTestId('dns-running-badge')).toHaveTextContent('Stopped');
      expect(screen.getByTestId('dns-nic-snapshot-badge')).toHaveTextContent('Snapshot standby');

      await user.click(dnsSwitch);
      await waitFor(() => {
        expect(screen.getByTestId('dns-running-badge')).toHaveTextContent('Running');
        expect(screen.getByTestId('dns-nic-snapshot-badge')).toHaveTextContent('NIC snapshot armed');
      });
      expect(
        within(screen.getByTestId('nic-adapter-row-Ethernet')).getByText('127.0.0.1'),
      ).toBeInTheDocument();

      // Restore NIC DNS
      await user.click(screen.getByTestId('dns-restore-nic-btn'));
      await waitFor(() => {
        expect(screen.getByTestId('dns-running-badge')).toHaveTextContent('Stopped');
        expect(screen.getByTestId('dns-nic-snapshot-badge')).toHaveTextContent('Snapshot standby');
      });
      expect(
        within(screen.getByTestId('nic-adapter-row-Ethernet')).queryByText('127.0.0.1'),
      ).not.toBeInTheDocument();
    },
    15000,
  );

  it(
    '4. Network Hub Tab 3 — Proxy (DPAPI) & Local CA Matrix (35 — AC-NET-02, AC-NET-03): saves authenticated proxy with <YOUR_PROXY_PASSWORD> placeholder (zero plaintext leaked), runs latency probe, renders 6 Multi-Runtime Local CA rows, exports .crt, and executes 1-click Renew all',
    async () => {
      const user = userEvent.setup();
      render(
        <>
          <NetworkPage />
          <ToastRegion />
        </>,
      );

      // Navigate to Tab 3: Proxy & Local CA
      await user.click(screen.getByRole('tab', { name: /Proxy & Local CA/i }));
      await screen.findByTestId('network-proxy-ca-tab');

      // Configure authenticated proxy with Windows DPAPI secret
      const plaintextSecret = 'CorpSuperSecretPass#2026';
      await user.type(screen.getByTestId('proxy-http-input'), 'http://proxy.corp.local:8080');
      await user.click(screen.getByTestId('proxy-auth-switch'));
      await user.type(screen.getByTestId('proxy-username-input'), 'qa-corp');
      await user.type(screen.getByTestId('proxy-password-input'), plaintextSecret);
      await user.click(screen.getByTestId('proxy-save-btn'));

      await waitFor(() => {
        expect(screen.getByTestId('proxy-dpapi-badge')).toBeInTheDocument();
      });

      // Plaintext password input wiped immediately, PowerShell snippet emits <YOUR_PROXY_PASSWORD> with zero plaintext leak
      expect(screen.getByTestId('proxy-password-input')).toHaveValue('');
      const psSnippet = screen.getByTestId('proxy-powershell-snippet');
      expect(psSnippet).toHaveTextContent('<YOUR_PROXY_PASSWORD>');
      expect(psSnippet.textContent).not.toContain(plaintextSecret);
      expect(document.body.textContent).not.toContain(plaintextSecret);

      // Run latency test
      await user.click(screen.getByTestId('proxy-test-latency-btn'));
      const latencyBox = await screen.findByTestId('proxy-latency-result');
      expect(latencyBox).toHaveTextContent('Reachable');
      expect(latencyBox).toHaveTextContent('HTTP 200');
      expect(latencyBox).toHaveTextContent('http://proxy.corp.local:8080');

      // All 6 Multi-Runtime Local CA entries render in Trust Matrix
      const expectedRuntimes = [
        'windows_root',
        'firefox_enterprise_roots',
        'node_extra_ca_certs',
        'php_openssl_cafile',
        'git_ssl_cainfo',
        'python_ssl_cert_file',
      ];
      for (const rt of expectedRuntimes) {
        expect(screen.getByTestId(`ca-runtime-row-${rt}`)).toBeInTheDocument();
      }

      // Export Root .crt (public certificate only, never .key)
      await user.click(screen.getByTestId('ca-export-crt-btn'));
      await waitFor(() => {
        const caSummary = screen.getByTestId('root-ca-summary-card');
        expect(caSummary).toHaveTextContent(/MyEnv-Root-CA\.crt/);
        expect(caSummary.textContent).not.toMatch(/MyEnv-Root-CA\.key/i);
      });

      // 1-click Renew all clears expiring soon badge across per-site SAN certs
      expect(screen.getByTestId('certs-expiring-badge')).toHaveTextContent('1 expiring soon');
      await user.click(screen.getByTestId('certs-renew-all-btn'));
      await waitFor(() => {
        expect(screen.queryByTestId('certs-expiring-badge')).not.toBeInTheDocument();
      });
      expect(screen.getByTestId('site-cert-row-storefront.test')).toHaveTextContent('730d left');
    },
    15000,
  );
});
