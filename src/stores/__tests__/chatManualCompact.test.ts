// manualCompact（chatCompactSlice）此前只被 characterization 覆盖；本文件承接其独有用例（I41 §1.2），
// 与 chatStreamStore.test.ts 的重复断言不迁入。
import { describe, it, expect, beforeEach, vi } from "vitest";

vi.mock("../../services/chat/chatService", async () => {
  const actual = await vi.importActual<
    typeof import("../../services/chat/chatService")
  >("../../services/chat/chatService");
  return {
    isCompactCancelled: actual.isCompactCancelled,
    chatService: {
      listConversations: vi.fn(() => Promise.resolve([])),
      listProviders: vi.fn(() => Promise.resolve([])),
      createConversation: vi.fn(() => Promise.resolve("conv-1")),
      getConversationPaginated: vi.fn(() => Promise.resolve(null)),
      listPendingQuestions: vi.fn(() => Promise.resolve([])),
      getConversationTokenUsage: vi.fn(() => Promise.resolve(null)),
      deleteConversation: vi.fn(() => Promise.resolve()),
      renameConversation: vi.fn(() => Promise.resolve()),
      updateConversationModel: vi.fn(() => Promise.resolve()),
      sendChatMessage: vi.fn(() => Promise.resolve()),
      cancelChat: vi.fn(() => Promise.resolve()),
      incrementGeneration: vi.fn(() => Promise.resolve()),
      deleteMessagePersist: vi.fn(() => Promise.resolve()),
      editMessage: vi.fn(() => Promise.resolve()),
      manualCompactConversation: vi.fn(() => Promise.resolve()),
      unlockConversation: vi.fn(() => Promise.resolve()),
      toggleConversationPin: vi.fn(() => Promise.resolve()),
      duplicateConversation: vi.fn(() => Promise.resolve()),
      batchDeleteConversations: vi.fn(() => Promise.resolve()),
      purgeConversations: vi.fn(() => Promise.resolve()),
      switchBranch: vi.fn(() => Promise.resolve()),
    },
  };
});

vi.mock("../../services/providerService", () => ({
  providerService: {
    listProviders: vi.fn(() => Promise.resolve([])),
  },
}));

vi.mock("../../services/system/logger", () => ({
  createLogger: () => ({
    error: vi.fn(),
    warn: vi.fn(),
    info: vi.fn(),
    debug: vi.fn(),
  }),
}));

vi.mock("../system/notifyStore", () => ({
  notifyError: vi.fn(),
  notifyWarning: vi.fn(),
  notifyInfo: vi.fn(),
  useNotifyStore: {
    getState: () => ({
      pending: [],
      notify: vi.fn(),
      dequeue: vi.fn(() => undefined),
    }),
    subscribe: () => () => {},
  },
}));

vi.mock("../agent/agentModeStore", () => ({
  useAgentModeStore: {
    getState: () => ({
      selectedModeId: null,
      modes: [],
      selectMode: vi.fn(),
    }),
    subscribe: () => () => {},
  },
}));

vi.mock("../providerStore", () => ({
  useProviderStore: {
    getState: () => ({ providers: [] }),
    subscribe: () => () => {},
  },
}));

vi.mock("../../utils/persistQueue", () => ({
  PersistQueue: class {
    enqueue = (fn: () => Promise<void>) => fn();
  },
}));

import { useChatStore } from "../chat/chatStore";
import { useChatStreamStore } from "../chat/chatStreamStore";
import { chatService } from "../../services/chat/chatService";
import { notifyError } from "../system/notifyStore";

describe("manualCompact — 运行期取消 / 失败分支（I41 §1.2）", () => {
  beforeEach(() => {
    vi.mocked(chatService.manualCompactConversation).mockReset();
    vi.mocked(notifyError).mockReset();
    useChatStore.setState({
      currentConversationId: "conv-1",
      messages: [],
    });
  });

  it("取消：结束流式、移除临时摘要气泡，且不提示失败", async () => {
    vi.mocked(chatService.manualCompactConversation).mockRejectedValueOnce(
      "Compaction cancelled",
    );

    await useChatStore.getState().manualCompact();

    expect(useChatStore.getState().messages).toEqual([]);
    expect(useChatStreamStore.getState().isStreaming).toBe(false);
    expect(notifyError).not.toHaveBeenCalled();
  });

  it("失败：移除临时气泡并提示失败", async () => {
    vi.mocked(chatService.manualCompactConversation).mockRejectedValueOnce(
      "Compaction failed",
    );

    await useChatStore.getState().manualCompact();

    expect(useChatStore.getState().messages).toEqual([]);
    expect(useChatStreamStore.getState().isStreaming).toBe(false);
    expect(vi.mocked(notifyError).mock.calls).toEqual([
      [
        "chat.errors.compactFailed.title",
        "chat.errors.compactFailed.description",
      ],
    ]);
  });
});
