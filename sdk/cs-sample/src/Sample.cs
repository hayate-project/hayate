// C# で書くアドオンの見本。文書でよく使われている語を裏のスレッドで数え、自分の窓に出す。スクリプトは使わない。
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;
using Hayate;

namespace CsSample
{
    using D = Dictionary<string, object>;

    public sealed class SampleAddOn : AddOn
    {
        Form win;
        public override void Start()
        {
            Host.Command("words", Show);
            Host.Op("cs.words", a => Count(J.S(a, "text")).Select(x => new D { { "word", x.Key }, { "n", x.Value } }).ToArray());   // スクリプトから hayate.dll.job('cs.words', { text })
            Host.On("save", d => Host.Do("status", new D { { "text", "C# の見本: 保存しました" } }));
        }
        public override void Close() { if (win != null) win.Dispose(); }

        static List<KeyValuePair<string, int>> Count(string text) { return Regex.Matches(text, @"\w+").Cast<Match>().GroupBy(m => m.Value).Select(g => new KeyValuePair<string, int>(g.Key, g.Count())).OrderByDescending(x => x.Value).ThenBy(x => x.Key, StringComparer.Ordinal).Take(1000).ToList(); }
        void Show()
        {
            string text = (string)Host.Do("ed.text", new D()); if (win == null || win.IsDisposed) { win = new Form { Text = "よく使われている語", Name = "cs-sample", ClientSize = new System.Drawing.Size(Ui.Px(320), Ui.Px(420)), StartPosition = FormStartPosition.CenterParent, ShowInTaskbar = false }; Scaling.Follow(win); }
            var l = new ListView { Dock = DockStyle.Fill, View = View.Details, FullRowSelect = true }; l.Columns.Add("語", Ui.Px(200)); l.Columns.Add("回数", Ui.Px(80), HorizontalAlignment.Right); foreach (Control c in win.Controls.Cast<Control>().ToArray()) c.Dispose(); win.Controls.Add(l); Theme.Apply(win); if (!win.Visible) win.Show(Host.Window);
            Task.Factory.StartNew(() =>
            {
                try { var r = Count(text); Host.Post(() => { if (l.IsDisposed) return; l.BeginUpdate(); foreach (var x in r) l.Items.Add(new ListViewItem(new[] { x.Key, x.Value.ToString("N0") })); l.EndUpdate(); win.Text = "よく使われている語 (" + r.Count + ")"; Host.Do("status", new D { { "text", "語 " + r.Count } }); }); } catch (Exception e) { Host.Fail(e.Message); }
            });
        }
    }
}
