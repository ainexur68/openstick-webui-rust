import { useEffect, useState } from "react";
import { useData } from "../../api";
import { Badge, Card, Form, Input, useActions } from "../../components";

type TTL = { enabled: boolean; ttl: number; ipv6: boolean };

const presets: [number, string][] = [
  [64, "Phone or tablet"],
  [128, "Windows computer"],
];

function TtlGuide() {
  return (
    <Card title="Choosing a value" subtitle="What the TTL tells the carrier about a device">
      <div className="guide">
        <p>
          Every operating system starts its packets at a fixed TTL, and each router on the
          way lowers it by one. Carriers read it to guess what kind of device sent the
          traffic.
        </p>
        <table className="guide-table">
          <thead>
            <tr>
              <th>Device</th>
              <th>Starts at</th>
              <th>Seen by carrier through the stick</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>Phone or tablet (Android, iPhone, iPad)</td>
              <td className="mono">64</td>
              <td className="mono">63</td>
            </tr>
            <tr>
              <td>Mac or Linux computer</td>
              <td className="mono">64</td>
              <td className="mono">63</td>
            </tr>
            <tr>
              <td>Windows computer</td>
              <td className="mono">128</td>
              <td className="mono">127</td>
            </tr>
            <tr>
              <td>The stick itself</td>
              <td className="mono">64</td>
              <td className="mono">64</td>
            </tr>
          </tbody>
        </table>
        <p>The carrier can read two things from this:</p>
        <ul>
          <li>
            <b>Phone or computer.</b> 64 means a phone or tablet. 128 means a Windows
            computer. Mac and Linux computers also use 64, so TTL alone cannot tell them
            from a phone.
          </li>
          <li>
            <b>Direct or shared.</b> One below the starting value (63 or 127) means the
            traffic passed through another device, which is how tethering is spotted.
          </li>
        </ul>
        <h4>Seen as a phone or tablet</h4>
        <ol>
          <li>
            Set <b className="mono">64</b>. Every device behind the stick, Windows
            included, then leaves with exactly 64, the value of a phone's own traffic.
          </li>
          <li>Keep the IPv6 hop limit option on. IPv6 shows the same pattern.</li>
          <li>Apply, then confirm on the stick. Every line should read ttl 64:</li>
        </ol>
        <pre className="code">sudo tcpdump -ni wwan0 -v -c 5 ip | grep -o "ttl [0-9]*"</pre>
        <h4>Seen as a computer</h4>
        <p>
          Set <b className="mono">128</b>. All traffic then looks like it comes straight from
          a Windows computer.
        </p>
        <h4>Why not 65</h4>
        <p>
          Guides often say 65. That only applies to routers that change the TTL before
          forwarding, so one is subtracted afterwards. This setting applies the value last,
          so 65 would leave as 65, which no phone sends.
        </p>
        <p className="muted">
          TTL is one signal among several. Carriers can also look at DNS lookups, such as
          Windows Update or desktop app domains, at browser user agents and at traffic
          patterns. A VPN hides those, but not its own volume. Check your plan's terms.
        </p>
      </div>
    </Card>
  );
}

function TtlCard({ saved, active }: { saved?: TTL; active?: boolean }) {
  const { act } = useActions();
  const [form, setForm] = useState<TTL>({ enabled: false, ttl: 64, ipv6: true });
  useEffect(() => {
    if (saved) setForm(saved);
  }, [saved?.enabled, saved?.ttl, saved?.ipv6]);
  const changed =
    !saved || saved.enabled !== form.enabled || saved.ttl !== form.ttl || saved.ipv6 !== form.ipv6;
  return (
    <Card
      title="Outgoing TTL"
      subtitle="Rewrites the TTL of every packet that leaves through the mobile uplink"
      actions={
        <Badge tone={active ? "green" : "neutral"}>{active ? `Active, TTL ${saved?.ttl}` : "Off"}</Badge>
      }
    >
      <Form
        submit={changed ? "Apply" : "Applied"}
        onSubmit={() =>
          act(
            "ttl.save",
            { enabled: String(form.enabled), ttl: String(form.ttl), ipv6: String(form.ipv6) },
            form.enabled
              ? `Set the TTL of all traffic leaving through wwan to ${form.ttl}? It applies now and after every reboot.`
              : "Turn off the TTL rewrite? Traffic leaves with its normal TTL again.",
          )
        }
      >
        <label className="check-row">
          <input
            type="checkbox"
            checked={form.enabled}
            onChange={(e) => setForm({ ...form, enabled: e.target.checked })}
          />
          Rewrite the TTL on outgoing traffic
        </label>
        <Input
          label="TTL value"
          type="number"
          min={1}
          max={255}
          required
          disabled={!form.enabled}
          value={form.ttl}
          onChange={(e) => setForm({ ...form, ttl: Number(e.target.value) })}
          hint="64 looks like a phone or tablet, 128 like a Windows computer. Every packet leaves with exactly this value."
        />
        <div className="inline-actions wrap">
          {presets.map(([value, label]) => (
            <button
              type="button"
              key={value}
              disabled={!form.enabled}
              className={form.ttl === value ? "active-choice" : ""}
              title={label}
              onClick={() => setForm({ ...form, ttl: value })}
            >
              {value}
              <small className="muted">{label}</small>
            </button>
          ))}
        </div>
        <label className="check-row">
          <input
            type="checkbox"
            disabled={!form.enabled}
            checked={form.ipv6}
            onChange={(e) => setForm({ ...form, ipv6: e.target.checked })}
          />
          Also set the IPv6 hop limit
        </label>
      </Form>
      <ul className="help-list muted">
        <li>Applies to wwan0 to wwan7 only. LAN, hotspot and VPN interfaces are not changed.</li>
        <li>VPN traffic is covered too, because the tunnel itself leaves through wwan.</li>
        <li>Stored in its own nftables table, inet openstick_ttl, separate from your managed rules.</li>
      </ul>
    </Card>
  );
}

export default function TtlTab() {
  const { data } = useData<{ ttl: TTL; active: boolean }>("ttl", 15000);
  return (
    <div className="grid one-two">
      <TtlCard saved={data?.ttl} active={data?.active} />
      <TtlGuide />
    </div>
  );
}
