/**
 * MCP-клиент для BPM AI Studio.
 * Подключается к локальному MCP-серверу (Streamable HTTP).
 * В установленном приложении фронтенд и MCP-сервер работают на одном origin,
 * поэтому используется относительный URL. В dev-режиме Vite (1420) — 127.0.0.1:3100.
 */

export const MCP_DISPLAY_ENDPOINT = import.meta.env.VITE_MCP_URL
  ? `${String(import.meta.env.VITE_MCP_URL).replace(/^https?:\/\//, '')}/mcp`
  : import.meta.env.DEV
    ? '127.0.0.1:3100/mcp'
    : `${window.location.host}/mcp`;

const MCP_BASE_URL =
  import.meta.env.VITE_MCP_URL || (import.meta.env.DEV ? 'http://127.0.0.1:3100' : '');
const MCP_ENDPOINT = `${MCP_BASE_URL}/mcp`;

let requestId = 0;

export interface MCPTool {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
}

export interface MCPToolResult<T = any> {
  success: boolean;
  data?: T;
  error?: { code: number; message: string; data?: unknown };
}

class MCPClient {
  private async call(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    requestId += 1;
    const payload = {
      jsonrpc: '2.0',
      id: requestId,
      method,
      params,
    };

    const response = await fetch(MCP_ENDPOINT, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(payload),
    });

    if (!response.ok) {
      throw new Error(`MCP HTTP error: ${response.status} ${response.statusText}`);
    }

    const json = await response.json();

    if (json.error) {
      throw new Error(json.error.message || `MCP error ${json.error.code}`);
    }

    return json.result;
  }

  async listTools(): Promise<MCPTool[]> {
    const result = (await this.call('tools/list', {})) as { tools?: MCPTool[] };
    return result?.tools || [];
  }

  async callTool<T = any>(
    toolName: string,
    toolArgs: Record<string, unknown>
  ): Promise<MCPToolResult<T>> {
    try {
      const result = await this.call('tools/call', {
        name: toolName,
        arguments: toolArgs,
      });
      return { success: true, data: result as T };
    } catch (error: unknown) {
      const message = error instanceof Error ? error.message : 'Unknown MCP error';
      return {
        success: false,
        error: {
          code: -32603,
          message,
        },
      };
    }
  }

  async healthCheck(): Promise<boolean> {
    try {
      const response = await fetch(`${MCP_BASE_URL}/health`, { method: 'GET' });
      return response.ok;
    } catch {
      return false;
    }
  }
}

export const mcpClient = new MCPClient();
