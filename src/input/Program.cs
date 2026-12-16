using System.Text;
using System.Text.Json;
using BleHid.Core;

Console.OutputEncoding = new UTF8Encoding(false);
Console.InputEncoding = new UTF8Encoding(false);
static void Report(object message) => Console.WriteLine(JsonSerializer.Serialize(message));

await using var hid = new BleHidPeripheral(requireEncryption: true);
hid.SelectLocal();
string? selected = null;
int pointerX = 0, pointerY = 0;
bool dragging = false;
try
{
    await hid.StartAsync();
    if (!hid.Diagnostics.Any(d => d.Step == "StartAdvertising" && d.Ok))
        throw new InvalidOperationException();
    Report(new { type = "bluetooth", pc = Environment.MachineName });
    while (await Console.In.ReadLineAsync() is { } line)
    {
        if (line == "list")
        {
            await hid.RefreshHostNamesAsync();
            var hosts = hid.Hosts().Select(h => new { id = h.DeviceId, name = h.Display });
            Report(new { type = "hosts", hosts });
            continue;
        }
        if (line.StartsWith("select ", StringComparison.Ordinal) && selected is null)
        {
            var id = line[7..];
            var index = hid.Hosts().ToList().FindIndex(h => h.DeviceId == id);
            if (!hid.SelectHost(index) || hid.SelectedHostId != id) break;
            selected = id;
            Report(new { type = "selected" });
            continue;
        }
        if (selected is null) continue;
        if (hid.SelectedHostId != selected || hid.IsLocalTarget) break;
        var input = line.Split(' ');
        if (input[0] == "K" && input.Length is >= 2 and <= 8)
            await hid.SendKeyboardAsync((KeyModifiers)byte.Parse(input[1]), input.Skip(2).Select(byte.Parse).ToArray());
        if (input[0] == "M" && input.Length == 5)
        {
            var buttons = (MouseButtons)byte.Parse(input[1]);
            pointerX = Math.Clamp(int.Parse(input[2]), 0, 32767);
            pointerY = Math.Clamp(int.Parse(input[3]), 0, 32767);
            dragging = buttons != MouseButtons.None;
            await hid.SendMouseAsync(buttons, pointerX, pointerY, int.Parse(input[4]));
        }
    }
}
catch (Exception)
{
    Report(new { type = "inputError" });
}
finally
{
    if (selected != null && selected == hid.SelectedHostId)
    {
        await hid.ReleaseKeysAsync();
        if (dragging) await hid.SendMouseAsync(MouseButtons.None, pointerX, pointerY, 0);
    }
    hid.SelectLocal();
}
