using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Windows;

namespace XbotInjectee;

/// <summary>
/// Minimal in-process bridge for legacy alphanumeric ShadowBot app IDs.
/// Exposes only three read/write actions:
///   1. GetCapabilities      — report live type/service availability and user
///   2. OpenExistingActivity — open an existing app/activity in Edit mode
///   3. PublishExistingDraft — publish an already-synced draft via RobotApi
/// </summary>
internal static class ActivityBridgeActions
{
    public record Result(bool ok, string detail, object data = null);

    public static readonly string[] Capabilities =
    {
        "OpenExistingActivity",
        "PublishExistingDraft",
    };

    private static readonly string[] OpenTypes =
    {
        "ShadowBot.Shell.Console.Common.IStudioManager",
        "ShadowBot.Components.Protocol.Swagger.IApiClient",
        "ShadowBot.Components.Swagger.Api.RobotApi",
        "ShadowBot.Runtime.Packages.Factories.AppService.DevelopAppEditingService",
        "ShadowBot.Runtime.Packages.DevelopmentPackageFactory",
        "ShadowBot.Runtime.Packages.InvokeSource",
        "ShadowBot.Shell.Console.Common.CreateStudioOptions",
        "ShadowBot.Components.Protocol.Swagger.OpenType",
        "ShadowBot.Shell.Development.StudioStartMode",
    };

    private static readonly string[] PublishTypes =
    {
        "ShadowBot.Shell.Console.Common.IStudioManager",
        "ShadowBot.Components.Protocol.Swagger.IApiClient",
        "ShadowBot.Components.Swagger.Api.RobotApi",
    };

    public static bool IsAppId(string value)
    {
        if (string.IsNullOrEmpty(value) || value.Length != 36) return false;
        for (var i = 0; i < 36; i++)
        {
            var c = value[i];
            if (i is 8 or 13 or 18 or 23)
            {
                if (c != '-') return false;
            }
            else if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')))
            {
                return false;
            }
        }
        return true;
    }

    private static string CurrentUserId()
    {
        var userType = ResolveType("ShadowBot.Runtime.User");
        var currentUser = userType?.GetProperty("Current", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
        return GetString(currentUser, "UUID");
    }

    private static Result VerifyAccount(string expectedUserId, bool isOpen, string appId)
    {
        if (string.IsNullOrWhiteSpace(expectedUserId))
        {
            return new Result(
                false,
                "BAD_USER_ID: expectedUserId is required",
                isOpen ? (object)new { appId, accepted = false } : new { appId, dispatched = false });
        }
        var actualUserId = CurrentUserId();
        if (string.IsNullOrEmpty(actualUserId) || !string.Equals(actualUserId, expectedUserId, StringComparison.Ordinal))
        {
            return new Result(
                false,
                $"ACCOUNT_MISMATCH: expected user {expectedUserId}, actual {actualUserId ?? "none"}",
                isOpen
                    ? (object)new { appId, expectedUserId, actualUserId, accepted = false }
                    : new { appId, expectedUserId, actualUserId, dispatched = false });
        }
        return null;
    }

    public static object GetCapabilities(string buildId)
    {
        var openMissing = OpenTypes.Where(t => ResolveType(t) == null).ToArray();
        var publishMissing = PublishTypes.Where(t => ResolveType(t) == null).ToList();
        var robotApiType = ResolveType("ShadowBot.Components.Swagger.Api.RobotApi");
        if (robotApiType != null && robotApiType.GetMethod("PublishDevelopedAppAsync", BindingFlags.Public | BindingFlags.Instance) == null)
            publishMissing.Add("RobotApi.PublishDevelopedAppAsync");
        var hasApplication = Application.Current != null;
        var hasStudio = false;
        bool? isBusy = null;
        string studioId = null;
        string currentUserId = null;

        if (hasApplication)
        {
            try
            {
                OnUi(() =>
                {
                    currentUserId = CurrentUserId();
                    var manager = ResolveIoCService("ShadowBot.Shell.Console.Common.IStudioManager");
                    if (manager != null)
                    {
                        var studio = GetProp(manager, "Studio");
                        hasStudio = studio != null;
                        if (GetProp(manager, "IsBusy") is bool b) isBusy = b;
                        if (studio != null)
                        {
                            var ws = GetProp(studio, "Workspace") ?? GetProp(GetProp(studio, "DataContext"), "Workspace");
                            studioId = GetString(ws, "UUID") ?? GetString(GetProp(studio, "Info"), "UUID");
                        }
                    }
                    return true;
                }, TimeSpan.FromSeconds(3));
            }
            catch (Exception ex)
            {
                BootstrapLog.Error("GetCapabilities UI probe: " + ex.Message);
            }
        }

        var supported = new List<string>();
        if (openMissing.Length == 0) supported.Add("OpenExistingActivity");
        if (publishMissing.Count == 0) supported.Add("PublishExistingDraft");

        return new
        {
            ok = true,
            controlProtocol = 3,
            authRequired = true,
            buildId,
            hasApplication,
            currentUserId,
            hasStudio,
            isBusy,
            studioId,
            capabilities = supported.ToArray(),
            missing = new
            {
                openExistingActivity = openMissing,
                publishExistingDraft = publishMissing,
            },
        };
    }

    public static Result OpenExistingActivity(string appId, string mode, string expectedUserId, int timeoutSeconds)
    {
        if (!IsAppId(appId))
            return new Result(false, "BAD_APP_ID: appId must be 8-4-4-4-12 ASCII alphanumeric", new { appId, accepted = false });
        if (!string.IsNullOrEmpty(mode) && !string.Equals(mode, "edit", StringComparison.OrdinalIgnoreCase))
            return new Result(false, "BAD_MODE: only edit mode is supported", new { appId, mode, accepted = false });
        if (string.IsNullOrWhiteSpace(expectedUserId))
            return new Result(false, "BAD_USER_ID: expectedUserId is required", new { appId, accepted = false });

        var timeout = TimeSpan.FromSeconds(Math.Clamp(timeoutSeconds, 15, 600));
        try
        {
            Result prepError = null;
            Result alreadyOpen = null;
            System.Threading.Tasks.Task pending = null;

            var started = OnUi(() =>
            {
                var accountError = VerifyAccount(expectedUserId, true, appId);
                if (accountError != null) { prepError = accountError; return false; }

                var manager = ResolveIoCService("ShadowBot.Shell.Console.Common.IStudioManager");
                var apiClient = ResolveIoCService("ShadowBot.Components.Protocol.Swagger.IApiClient");
                if (manager == null || apiClient == null)
                {
                    prepError = new Result(false, "SERVICE_UNAVAILABLE: IStudioManager or IApiClient unavailable", new { appId, accepted = false });
                    return false;
                }

                var existingStudio = GetProp(manager, "Studio");
                if (existingStudio != null)
                {
                    var ws = GetProp(existingStudio, "Workspace") ?? GetProp(GetProp(existingStudio, "DataContext"), "Workspace");
                    var currentUuid = GetString(ws, "UUID") ?? GetString(GetProp(existingStudio, "Info"), "UUID");
                    alreadyOpen = new Result(true, "studio already open", new { appId, accepted = false, alreadyOpen = true, currentUuid });
                    return false;
                }

                if (GetProp(manager, "IsBusy") is bool busy && busy)
                {
                    prepError = new Result(false, "STUDIO_BUSY: StudioManager is busy", new { appId, accepted = false });
                    return false;
                }

                var robotApiType = ResolveType("ShadowBot.Components.Swagger.Api.RobotApi");
                var pkgAppServiceType = ResolveType("ShadowBot.Runtime.Packages.Factories.AppService.DevelopAppEditingService");
                var devFactoryType = ResolveType("ShadowBot.Runtime.Packages.DevelopmentPackageFactory");
                var invokeSourceType = ResolveType("ShadowBot.Runtime.Packages.InvokeSource");
                var optionsType = ResolveType("ShadowBot.Shell.Console.Common.CreateStudioOptions");
                var openTypeEnum = ResolveType("ShadowBot.Components.Protocol.Swagger.OpenType");
                var startModeEnum = ResolveType("ShadowBot.Shell.Development.StudioStartMode");
                if (robotApiType == null || pkgAppServiceType == null || devFactoryType == null
                    || invokeSourceType == null || optionsType == null || openTypeEnum == null || startModeEnum == null)
                {
                    prepError = new Result(false, "TYPES_MISSING: ShadowBot package factory or studio option types missing", new { appId, accepted = false });
                    return false;
                }

                var robotApi = Activator.CreateInstance(robotApiType, apiClient);
                var pkgAppService = Activator.CreateInstance(pkgAppServiceType, robotApi, appId);
                var factory = Activator.CreateInstance(devFactoryType, pkgAppService, apiClient);
                Set(factory, "Source", Enum.Parse(invokeSourceType, "Edit"));

                var options = Activator.CreateInstance(optionsType);
                Set(options, "OpenType", Enum.Parse(openTypeEnum, "None"));
                Set(options, "StudioStartMode", Enum.Parse(startModeEnum, "Normal"));

                var createMethod = manager.GetType().GetMethods(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)
                    .FirstOrDefault(m => m.Name == "CreateStudioAsync" && m.GetParameters().Length == 2);
                if (createMethod == null)
                {
                    prepError = new Result(false, "METHOD_MISSING: IStudioManager.CreateStudioAsync missing", new { appId, accepted = false });
                    return false;
                }

                BootstrapLog.Info($"activity.open packageFactory app={appId} user={expectedUserId}");
                pending = createMethod.Invoke(manager, new object[] { factory, options }) as System.Threading.Tasks.Task;
                if (pending == null)
                {
                    prepError = new Result(false, "OPEN_FAILED: CreateStudioAsync did not return a Task", new { appId, accepted = false });
                    return false;
                }
                return true;
            }, TimeSpan.FromSeconds(15));

            if (alreadyOpen != null) return alreadyOpen;
            if (!started) return prepError ?? new Result(false, "failed to prepare CreateStudioAsync", new { appId, accepted = false });

            // Never block the WPF dispatcher while waiting for Studio to initialize.
            pending.WaitAsync(timeout).GetAwaiter().GetResult();

            return OnUi(() =>
            {
                var manager = ResolveIoCService("ShadowBot.Shell.Console.Common.IStudioManager");
                var studio = GetProp(manager, "Studio") ?? GetProp(pending, "Result");
                if (studio == null)
                    return new Result(false, $"OPEN_NO_STUDIO: CreateStudioAsync completed without opening Studio for {appId}", new { appId, accepted = true, opened = false });

                var ws = GetProp(studio, "Workspace") ?? GetProp(GetProp(studio, "DataContext"), "Workspace");
                var wsUuid = GetString(ws, "UUID");
                var infoUuid = GetString(GetProp(studio, "Info"), "UUID");
                var actualUuid = !string.IsNullOrEmpty(wsUuid) ? wsUuid : infoUuid;
                if (actualUuid != appId)
                    return new Result(false, $"OPEN_MISMATCH: Studio opened unexpected app {actualUuid ?? "none"} instead of {appId}", new { appId, accepted = true, opened = true, studioUuid = actualUuid });

                return new Result(true, "opened in edit mode", new { appId, accepted = true, opened = true, alreadyOpen = false, studioUuid = actualUuid, mode = "edit" });
            }, TimeSpan.FromSeconds(15));
        }
        catch (Exception ex)
        {
            BootstrapLog.Error($"ActivityBridgeActions.OpenExistingActivity: {ex}");
            return new Result(false, $"{ex.GetType().Name}: {ex.Message}", new { appId, stage = "open" });
        }
    }

    public static Result PublishExistingDraft(string appId, string updateLog, string expectedUserId, int timeoutSeconds)
    {
        if (!IsAppId(appId))
            return new Result(false, "BAD_APP_ID: appId must be 8-4-4-4-12 ASCII alphanumeric", new { appId, dispatched = false });
        if (string.IsNullOrWhiteSpace(expectedUserId))
            return new Result(false, "BAD_USER_ID: expectedUserId is required", new { appId, dispatched = false });

        var timeout = TimeSpan.FromSeconds(Math.Clamp(timeoutSeconds, 15, 600));
        System.Threading.Tasks.Task pending = null;
        try
        {
            var setup = OnUi(() =>
            {
                var accountError = VerifyAccount(expectedUserId, false, appId);
                if (accountError != null) return accountError;

                var manager = ResolveIoCService("ShadowBot.Shell.Console.Common.IStudioManager");
                if (manager != null)
                {
                    if (GetProp(manager, "Studio") != null)
                        return new Result(false, "PUBLISH_STUDIO_NOT_READY: Studio is still open", new { appId, dispatched = false });
                    if (GetProp(manager, "IsBusy") is bool busy && busy)
                        return new Result(false, "PUBLISH_STUDIO_NOT_READY: StudioManager is busy", new { appId, dispatched = false });
                }

                var userType = ResolveType("ShadowBot.Runtime.User");
                var currentUser = userType?.GetProperty("Current", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
                var apiClient = GetProp(currentUser, "ApiClient")
                    ?? ResolveIoCService("ShadowBot.Components.Protocol.Swagger.IApiClient");
                var robotApiType = ResolveType("ShadowBot.Components.Swagger.Api.RobotApi");
                if (apiClient == null || robotApiType == null)
                    return new Result(false, "SERVICE_UNAVAILABLE: IApiClient or RobotApi unavailable", new { appId, dispatched = false });

                var publishMethod = robotApiType.GetMethod("PublishDevelopedAppAsync", BindingFlags.Public | BindingFlags.Instance);
                if (publishMethod == null)
                    return new Result(false, "METHOD_MISSING: RobotApi.PublishDevelopedAppAsync missing", new { appId, dispatched = false });

                var robotApi = Activator.CreateInstance(robotApiType, apiClient);
                BootstrapLog.Info($"activity.publish robotApi app={appId} user={expectedUserId} updateLogLen={updateLog?.Length ?? 0}");
                pending = publishMethod.Invoke(robotApi, new object[] { appId, updateLog ?? "" }) as System.Threading.Tasks.Task;
                if (pending == null)
                    return new Result(false, "PUBLISH_FAILED: PublishDevelopedAppAsync did not return a Task", new { appId, dispatched = false });

                return new Result(true, "publish requested", new { appId, dispatched = true });
            }, TimeSpan.FromSeconds(15));

            if (!setup.ok) return setup;

            pending.WaitAsync(timeout).GetAwaiter().GetResult();
            BootstrapLog.Info($"activity.publish completed app={appId}");
            return new Result(true, "published", new { appId, dispatched = true });
        }
        catch (TimeoutException)
        {
            BootstrapLog.Error($"ActivityBridgeActions.PublishExistingDraft timed out app={appId}");
            return new Result(false, "PUBLISH_WAIT_TIMEOUT: publish request dispatched but confirmation timed out", new { appId, dispatched = true });
        }
        catch (Exception ex)
        {
            var inner = ex is TargetInvocationException tie && tie.InnerException != null ? tie.InnerException : ex;
            BootstrapLog.Error($"ActivityBridgeActions.PublishExistingDraft: {inner}");
            return new Result(false, $"{inner.GetType().Name}: {inner.Message}", new { appId, dispatched = pending != null, stage = "publish" });
        }
    }

    private static object ResolveIoCService(string typeFullName)
    {
        var type = ResolveType(typeFullName);
        if (type == null) return null;
        var iocType = ResolveType("Caliburn.Micro.IoC") ?? Type.GetType("Caliburn.Micro.IoC, Caliburn.Micro");
        var getInstance = iocType?.GetField("GetInstance", BindingFlags.Public | BindingFlags.Static)
            ?.GetValue(null) as Func<Type, string, object>;
        return getInstance?.Invoke(type, null);
    }

    private static object GetProp(object obj, string propName) =>
        obj?.GetType().GetProperty(propName, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)
            ?.GetValue(obj);

    private static string GetString(object obj, string propName) =>
        GetProp(obj, propName)?.ToString();

    private static void Set(object obj, string propName, object value)
    {
        var p = obj.GetType().GetProperty(propName, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
        if (p == null || !p.CanWrite) return;
        p.SetValue(obj, value);
    }

    private static Type ResolveType(string fullName)
    {
        foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
        {
            try
            {
                var t = asm.GetType(fullName, throwOnError: false);
                if (t != null) return t;
            }
            catch { }
        }
        return null;
    }

    private static T OnUi<T>(Func<T> work, TimeSpan timeout)
    {
        var app = Application.Current ?? throw new InvalidOperationException("no live client application");
        if (app.Dispatcher.CheckAccess()) return work();
        var op = app.Dispatcher.InvokeAsync(work);
        if (!op.Task.Wait(timeout))
        {
            if (op.Abort()) throw new TimeoutException("UI busy; queued operation cancelled");
            throw new TimeoutException("UI operation started; outcome unknown, inspect before retrying");
        }
        return op.Task.GetAwaiter().GetResult();
    }
}
