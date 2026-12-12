import { useEffect, useState } from "react";

function useCrucibleQuery<Value>(
  query: () => Promise<Value | undefined>,
  key: string,
): Value | undefined {
  const [result, setResult] = useState<{
    readonly key: string;
    readonly value: Value | undefined;
  }>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      try {
        const value = await query();
        if (current) {
          setResult({ key, value });
        }
      } catch {
        if (current) {
          setResult(undefined);
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [key, query]);
  if (result?.key === key) {
    return result.value;
  }
  return undefined;
}

export { useCrucibleQuery };
