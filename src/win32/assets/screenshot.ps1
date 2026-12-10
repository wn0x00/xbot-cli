# Embedded CLI worker: capture one verified HWND/PID, encode PNG/JPEG, return JSON.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
try {
    $request = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($requestBase64)) | ConvertFrom-Json
    Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class XbotWindowScreenshot {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    static void Validate(IntPtr window, uint pid, IntPtr process) {
        uint owner;
        GetWindowThreadProcessId(window, out owner);
        if (!IsWindow(window) || owner != pid || WaitForSingleObject(process, 0) != 258)
            throw new InvalidOperationException("WIN32_TARGET_MISMATCH|窗口不属于指定 PID，或目标进程已经退出");
        if (!IsWindowVisible(window) || IsIconic(window))
            throw new InvalidOperationException("WIN32_WINDOW_NOT_VISIBLE|窗口隐藏或最小化；请先使目标窗口可见，再截图");
    }

    public static byte[] Capture(long handle, uint pid, string format, int quality, out int width, out int height) {
        IntPtr window = new IntPtr(handle);
        IntPtr process = OpenProcess(0x101000, false, pid); // query limited + synchronize
        if (process == IntPtr.Zero)
            throw new InvalidOperationException("WIN32_TARGET_ACCESS_FAILED|无法查询目标进程；请核对 PID 和权限");
        IntPtr previous = IntPtr.Zero;
        try {
            Validate(window, pid, process);
            previous = SetThreadDpiAwarenessContext(new IntPtr(-4));
            Rect rect;
            if (!GetWindowRect(window, out rect)) throw new InvalidOperationException("WIN32_SCREENSHOT_FAILED|无法读取窗口尺寸");
            long w = (long)rect.Right - rect.Left, h = (long)rect.Bottom - rect.Top;
            if (w <= 0 || h <= 0 || w > 32768 || h > 32768 || w * h > 32000000)
                throw new InvalidOperationException("WIN32_SCREENSHOT_TOO_LARGE|窗口尺寸无效或超过 3200 万像素");
            width = (int)w; height = (int)h;
            using (Bitmap image = new Bitmap(width, height, PixelFormat.Format24bppRgb)) {
                using (Graphics graphics = Graphics.FromImage(image)) {
                    IntPtr dc = graphics.GetHdc();
                    try {
                        if (!PrintWindow(window, dc, 2))
                            throw new InvalidOperationException("WIN32_SCREENSHOT_FAILED|目标窗口不支持 PrintWindow 截图，或权限不足");
                    } finally { graphics.ReleaseHdc(dc); }
                }
                Validate(window, pid, process);
                Rect after;
                if (!GetWindowRect(window, out after) || rect.Right - rect.Left != after.Right - after.Left || rect.Bottom - rect.Top != after.Bottom - after.Top)
                    throw new InvalidOperationException("WIN32_WINDOW_CHANGED|截图期间窗口尺寸发生变化，请重新核对窗口");
                using (MemoryStream stream = new MemoryStream()) {
                    if (format == "jpeg") {
                        ImageCodecInfo codec = Array.Find(ImageCodecInfo.GetImageEncoders(), c => c.FormatID == ImageFormat.Jpeg.Guid);
                        using (EncoderParameters parameters = new EncoderParameters(1)) {
                            parameters.Param[0] = new EncoderParameter(Encoder.Quality, (long)quality);
                            image.Save(stream, codec, parameters);
                        }
                    } else { image.Save(stream, ImageFormat.Png); }
                    if (stream.Length > 11000000)
                        throw new InvalidOperationException("WIN32_SCREENSHOT_TOO_LARGE|编码图像超过 11 MB，请缩小窗口或使用 JPEG");
                    return stream.ToArray();
                }
            }
        } finally {
            if (previous != IntPtr.Zero) SetThreadDpiAwarenessContext(previous);
            CloseHandle(process);
        }
    }
}
'@
    $width = 0; $height = 0
    $quality = if ($null -eq $request.quality) { 90 } else { [int]$request.quality }
    $image = [XbotWindowScreenshot]::Capture([long]$request.hwnd, [uint32]$request.pid, [string]$request.format, $quality, [ref]$width, [ref]$height)
    [Console]::WriteLine((@{ok=$true; data=@{backend='PrintWindow'; hwnd=$request.hwnd; pid=$request.pid; format=$request.format; width=$width; height=$height; image_base64=[Convert]::ToBase64String($image)}} | ConvertTo-Json -Depth 5 -Compress))
} catch {
    $message = $_.Exception.GetBaseException().Message
    $parts = $message -split '\|', 2
    $code = if ($parts.Count -eq 2 -and $parts[0] -match '^WIN32_[A-Z_]+$') { $parts[0] } else { 'WIN32_SCREENSHOT_FAILED' }
    $description = if ($parts.Count -eq 2) { $parts[1] } else { 'Windows 截图子进程失败；请检查窗口、权限及系统组件' }
    [Console]::WriteLine((@{ok=$false; code=$code; message=$description} | ConvertTo-Json -Compress))
    exit 1
}
