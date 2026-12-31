import type { Translations } from "@/i18n/translations/types";

/** First-run onboarding: canvas guide card, gesture card, sample data, completion toast, built-in templates. */
export const zhOnboarding = {
  // 画布空态引导卡
  onboardingStartTitle: "从这里开始",
  onboardingStartDesc:
    "数据已经就位. 选一个操作就能开始, 走完再决定要不要串成一条链",
  onboardingAddStep: "添加一个操作",
  onboardingAddStepDesc: "拖进来改, 或选一个任务开始",
  onboardingAskAi: "直接描述需求",
  onboardingAskAiDesc: "「按地区汇总金额」",
  onboardingSeeExample: "用示例数据试一下",
  onboardingSeeExampleDesc: "销售数据整理示例: 打开就能看到处理记录",
  onboardingBranchNote:
    "新加的节点会自成一条分支, 直接就能执行; 想串起来再连线",
  onboardingDismiss: "我知道了",
  onboardingDismissHint: "关闭后不再自动出现, 可在设置里找回",

  // 示例数据
  onboardingSampleFailed: "示例数据准备失败: {error}",
  // 示例逐步骤回放: 只写中文动作, 不出现命令名
  onboardingDemoRevealAction1: "去掉金额为空的行",
  onboardingDemoRevealAction2: "去掉完全重复的行",
  onboardingDemoRevealAction3: "按地区汇总金额",
  onboardingDemoRevealRunning: "三步装好了, 正在跑一遍…",
  onboardingDemoRevealReady: "三步都在画布上了, 点「跑一遍」看结果",
  onboardingDemoRevealNext: "下一步",
  onboardingDemoRevealRun: "跑一遍",
  onboardingDemoRevealSkip: "跳过",

  // 设置页
  onboardingReset: "新手引导",
  onboardingResetDesc: "清除「已看过引导」标记, 下次打开文件时重新显示",

  // 模板库
  myTemplatesGroup: "我的模板",
  builtinTplDemoName: "示例",
  builtinTplDemoDesc:
    "含一份示例销售数据, 三步清理并汇总. 打开即可运行, 不需要准备文件",
  builtinStepSearchAmount: "1 去掉金额为空的行",
  builtinStepDedup: "2 去除重复行",
  builtinStepGroupByRegion: "3 按地区汇总金额",
  builtinTplDedupName: "去重并筛选",
  builtinTplDedupDesc: "去掉金额为空的行和完全重复的行, 适合先看一张干净的表",
  builtinTplCategoryName: "按品类汇总数量",
  builtinTplCategoryDesc: "按品类合计数量, 看清哪类卖得最多",
  builtinStepGroupByCategory: "按品类汇总数量",
  builtinTplMergeName: "合并 3 个分店报表",
  builtinTplMergeDesc: "把 3 份分店 CSV 拼成一张表, 再按地区汇总金额",
  builtinStepCatBranches: "1 合并 3 个分店报表",
  emptyExamplesTitle: "示例与模板",
} satisfies Partial<Translations>;
